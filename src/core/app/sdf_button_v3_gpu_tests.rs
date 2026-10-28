use super::*;
use crate::core::event::*;
use crate::renderer::sdf_frame_custody::SdfFramePlan;
use crate::runtime::binding_registry::BindingRegistry;

struct ReferenceETrial {
    renderer: WgpuRenderer,
    compositor: Compositor,
    surface: SurfaceId,
    tree: WidgetTree,
    root: NodeId,
    button: NodeId,
    owner: TreeWidgetId,
    domains: InteractionDomains,
    router: EventRouter,
    fusion: InputFusion,
    bindings: BindingRegistry,
    harness: RetainedSceneTestHarness,
    scenes: HashMap<SurfaceId, SceneGraph>,
    theme: Theme,
    scale: f32,
    require_image: bool,
}

impl ReferenceETrial {
    fn new(
        dark: bool,
        scale: f32,
        face_width: f32,
        child_caption: bool,
    ) -> (Self, Rc<Cell<usize>>, TreeWidgetId) {
        let mut renderer =
            pollster::block_on(WgpuRenderer::new_headless()).expect("real V3 GPU required");
        let bounds = RectF::new(0.0, 0.0, 240.0, 100.0);
        let mut compositor = Compositor::new(bounds);
        let surface = compositor.create_surface(0, bounds, SceneKey::BASE);
        renderer
            .register_headless_render_target(
                surface,
                ((240.0 * scale) as u32, (100.0 * scale) as u32),
                scale,
            )
            .unwrap();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(
                Flex::column()
                    .with_padding(EdgeInsets::all(20.0))
                    .with_spacing(16.0)
                    .with_align_items(Alignment::Start)
                    .with_background(Color::from_hex(if dark { 0x242424 } else { 0xF2F2F2 })),
            ),
            None,
            0,
        );
        tree.set_overflow(root, OverflowMode::Clip);
        let holder = tree.add_child(
            root,
            Box::new(Container::empty().with_width(face_width).with_height(30.0)),
            None,
            0,
        );
        let clicks = Rc::new(Cell::new(0));
        let count = clicks.clone();
        let button = if child_caption {
            let node = tree.add_child(holder, Box::new(Button::new(NodeId(0))), None, 0);
            let label = tree.add_child(node, Box::new(Label::new("Stage")), None, 0);
            crate::replace_widget!(
                tree,
                node,
                Button::new(label).on_click(move || count.set(count.get() + 1))
            );
            node
        } else {
            tree.add_child(
                holder,
                Box::new(Button::with_text("Stage").on_click(move || count.set(count.get() + 1))),
                None,
                0,
            )
        };
        tree.node_mut(button)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<Button>()
            .unwrap()
            .request_sdf_material(Some(if dark {
                ButtonSdfRestingProfile::DarkV3
            } else {
                ButtonSdfRestingProfile::LightV3
            }))
            .unwrap();
        let owner = tree.node(button).unwrap().id;
        let peer = tree.add_child(root, Box::new(Label::new("Peer")), None, 0);
        let peer_id = tree.node(peer).unwrap().id;
        (
            Self {
                renderer,
                compositor,
                surface,
                tree,
                root,
                button,
                owner,
                domains: InteractionDomains::new(),
                router: EventRouter::new(),
                fusion: InputFusion::new(),
                bindings: BindingRegistry::new(),
                harness: RetainedSceneTestHarness::new(),
                scenes: HashMap::new(),
                theme: if dark { Theme::dark() } else { Theme::light() },
                scale,
                require_image: false,
            },
            clicks,
            peer_id,
        )
    }

    fn request(&self) -> crate::widgets::button::ButtonSdfRequestSnapshot {
        self.tree
            .node(self.button)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<Button>()
            .unwrap()
            .sdf_request_snapshot()
            .unwrap()
    }

    fn image(&self) -> crate::core::widget::ButtonSdfPaintInput {
        self.harness.cache.sdf_paint_inputs.as_ref().unwrap()[&self.owner].clone()
    }

    fn frame(&mut self) {
        test_begin_frame_layout_tracking();
        let target = self
            .renderer
            .custom_render_target_snapshot(self.surface)
            .unwrap();
        let focused = self.domains.primary_state().focus_manager.focused();
        let mode = self.domains.primary_state().keyboard_mode;
        let mut triggers = Vec::new();
        let outcome = build_canonical_scene_reusing(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(240.0, 100.0)),
            &self.theme,
            &mut self.renderer,
            &crate::core::icons::builtin_registry(),
            self.harness.frame_time_ms,
            0.0,
            &mut self.harness.transition_layer,
            &mut self.harness.active_layout_transitions,
            None,
            self.scale,
            Some(target),
            &mut self.harness.custom_render_presentation_bindings,
            None,
            None,
            false,
            &mut triggers,
            TooltipSceneInput::Explicit(None),
            focused,
            mode,
            None,
            false,
            &mut self.harness.recycled_scene,
            &mut self.harness.cache,
            Some(GestureSceneAccess {
                domains: &mut self.domains,
                window: WindowId::PRIMARY,
                router: &mut self.router,
                fusion: &mut self.fusion,
            }),
            Some(prepare_canonical_sdf_materials),
        );
        if let Some(scene) = outcome.scene {
            self.scenes.insert(self.surface, scene);
        }
        self.harness.frame_time_ms += 16;
        self.renderer.drain_pending_image_registrations();
        self.harness
            .cache
            .admit_sdf_materials_after_paint(&mut self.renderer, &self.tree);
        self.renderer
            .gpu_resources()
            .device
            .poll(wgpu::PollType::Poll)
            .unwrap();
        if self.require_image {
            let input = self.image();
            let image = input
                .image
                .as_ref()
                .expect("V3 state transition cannot lose its image");
            assert_eq!(input.requested_revision, self.request().revision);
            assert_eq!(image.binding.availability(), Ok(()));
            assert!(
                self.harness
                    .cache
                    .sdf_scene_custody
                    .has_reference(&input.key, image.binding.identity())
            );
            assert!(
                self.harness
                    .cache
                    .sdf_material_staging
                    .as_ref()
                    .unwrap()
                    .retained_generation_count()
                    <= 2
            );
        }
    }

    fn settle(&mut self, pressed: bool) -> ImageBinding {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            assert!(
                Instant::now() < deadline,
                "real V3 generation did not settle"
            );
            self.frame();
            let request = self.request();
            assert_eq!(request.pressed, pressed);
            if let Some(input) = self
                .harness
                .cache
                .sdf_paint_inputs
                .as_ref()
                .and_then(|inputs| inputs.get(&self.owner))
            {
                if input.key.revision() == request.basis_revision
                    && input.requested_revision == request.revision
                {
                    if let Some(image) = &input.image {
                        assert_eq!(image.uv.x, if pressed { 0.5 } else { 0.0 });
                        return image.binding.clone();
                    }
                }
            }
            std::thread::yield_now();
        }
    }

    fn pixels(&mut self, binding: &ImageBinding) -> Vec<[u8; 4]> {
        let plan = DrawPlanBuilder::new().build_multi(
            &self.scenes,
            self.compositor.snapshot_multi(),
            &mut MeshCache::new(),
            |_| self.scale,
            0,
        );
        let compiled = self
            .renderer
            .compile_sdf_frame(
                SdfFramePlan::new(plan, self.harness.cache.sdf_scene_custody.clone()),
                None,
            )
            .unwrap()
            .unwrap();
        let data = compiled.plan().surface_compiled_data(self.surface).unwrap();
        let image_batch = data
            .frame_batches
            .batches
            .iter()
            .find(|batch| {
                batch.key.pipeline == PipelineId::Image
                    && batch.key.texture_id == Some(binding.identity().texture_id())
                    && batch.key.image_generation == Some(binding.identity().generation())
            })
            .expect("current admitted SDF Image batch");
        assert_eq!(
            image_batch.clip_state.rect,
            RectF::new(0.0, 0.0, 240.0, 100.0),
            "expanded E keeps the actual inherited root clip"
        );
        let gpu = self.renderer.gpu_resources();
        let (width, height) = ((240.0 * self.scale) as u32, (100.0 * self.scale) as u32);
        let output = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("reference-E canonical Button pixels"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: gpu.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let complete = compiled
            .submit_headless_for_test(
                &self.renderer,
                self.surface,
                &output.create_view(&Default::default()),
            )
            .unwrap();
        poll_until(&gpu.device, &complete);
        read_pixels(&gpu, &output, width, height)
    }

    fn pointer(&mut self, down: bool) {
        self.pointer_at(down, Point::new(80.0, 35.0));
    }

    fn hover_at(&mut self, pos: Point) {
        self.router.route_input_event(
            &mut self.tree,
            FusedInputEvent::PointerMove {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                delta: (0.0, 0.0),
                device: PointerDevice::Mouse,
                buttons: PointerButtonsState::default(),
            },
            Some(self.root),
            self.renderer.text_engine_mut(),
            None,
            self.domains.primary_state_mut(),
            &mut self.bindings,
        );
    }

    fn pointer_at(&mut self, down: bool, pos: Point) {
        let time = Instant::now();
        let event = if down {
            FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time,
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            }
        } else {
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time,
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            }
        };
        self.router.route_input_event(
            &mut self.tree,
            event,
            Some(self.root),
            self.renderer.text_engine_mut(),
            None,
            self.domains.primary_state_mut(),
            &mut self.bindings,
        );
    }
}

fn verify_narrow_stage(dark: bool, scale: f32, directory: &std::path::Path) {
    use crate::core::paint::{LAYER_CONTENT, LAYER_FOCUS};
    use std::io::Write;

    let (mut trial, clicks, peer) = ReferenceETrial::new(dark, scale, 84.0, true);
    let binding = trial.settle(false);
    trial.require_image = true;
    let face = trial.tree.get_absolute_paint_rect(trial.button).unwrap();
    assert_eq!(face, RectF::new(20.0, 20.0, 84.0, 30.0));
    let run = trial
        .renderer
        .text_engine_mut()
        .shape_styled("Stage", None, 13.0)
        .unwrap();
    assert!(run.width + 2.0 * trial.theme.geometry.button.padding_x <= face.width);
    let peer_local = trial.harness.local_fragment(peer).unwrap();
    let local = leaves(&trial.harness.local_fragment(trial.owner).unwrap());
    assert!(!local.iter().any(
        |node| matches!(node, SceneNode::BorderRect(border) if border.z_index == LAYER_FOCUS + 1)
    ));
    let label = local
        .iter()
        .find_map(|node| match node {
            SceneNode::Text(text) if text.text == "Stage" => Some(text.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(label.font_size, 13.0);
    assert!((label.position.x - (face.x + (face.width - run.width) * 0.5)).abs() < 0.001);
    let input = trial.image();
    let image = input.image.unwrap();
    let outsets = if scale == 1.0 {
        [4.4, 4.4, 3.3, 5.5]
    } else {
        [4.15, 4.15, 3.05, 5.25]
    };
    let expected = RectF::new(
        face.x - outsets[0],
        face.y - outsets[2],
        face.width + outsets[0] + outsets[1],
        face.height + outsets[2] + outsets[3],
    );
    assert_eq!(image.coverage, expected);
    let resting = trial.pixels(&binding);
    let width = (240.0 * scale) as usize;
    let at = |pixels: &[[u8; 4]], x: f32, y: f32| {
        pixels[(y * scale) as usize * width + (x * scale) as usize]
    };
    assert!(at(&resting, 62.0, 52.0)[0] < at(&resting, 62.0, 56.0)[0]);
    assert_eq!(
        at(&resting, 62.0, 56.0),
        if dark {
            [36, 36, 36, 255]
        } else {
            [242, 242, 242, 255]
        }
    );
    let resting_request = trial.request();
    trial.hover_at(Point::new(62.0, 35.0));
    trial.frame();
    assert_eq!(
        trial.request(),
        resting_request,
        "hover does not regenerate the pair"
    );
    assert_eq!(
        trial.image().image.as_ref().unwrap().binding.identity(),
        binding.identity()
    );
    assert_eq!(trial.domains.primary_state().focus_manager.focused(), None);
    let hovered = leaves(&trial.harness.local_fragment(trial.owner).unwrap());
    let hover_border: Vec<_> = hovered
        .iter()
        .filter_map(|node| match node {
            SceneNode::BorderRect(border) if border.z_index == LAYER_CONTENT + 1 => Some(border),
            _ => None,
        })
        .collect();
    assert_eq!(hover_border.len(), 1);
    assert_eq!(hover_border[0].rect, face);
    assert_eq!(
        hover_border[0].radius, 3.0,
        "hover preserves the V3 face silhouette"
    );
    assert!(!hovered.iter().any(
        |node| matches!(node, SceneNode::BorderRect(border) if border.z_index == LAYER_FOCUS + 1)
    ));
    assert!(Arc::ptr_eq(
        &peer_local,
        &trial.harness.local_fragment(peer).unwrap()
    ));
    let hover_pixels = trial.pixels(&binding);
    trial.hover_at(Point::new(170.0, 85.0));
    trial.frame();
    assert_eq!(trial.request(), resting_request);
    assert!(!leaves(&trial.harness.local_fragment(trial.owner).unwrap()).iter().any(|node| matches!(node, SceneNode::BorderRect(border) if border.z_index == LAYER_CONTENT + 1)));
    assert_eq!(
        trial.pixels(&binding),
        resting,
        "leaving hover restores the same retained material"
    );
    trial.pointer(true);
    trial.frame();
    assert_eq!(
        trial.image().image.as_ref().unwrap().binding.identity(),
        binding.identity()
    );
    assert_eq!(trial.image().image.as_ref().unwrap().uv.x, 0.5);
    let focused = leaves(&trial.scenes[&trial.surface].root);
    let cue: Vec<_> = focused
        .iter()
        .filter_map(|node| match node {
            SceneNode::BorderRect(border) if border.z_index == LAYER_FOCUS + 1 => Some(border),
            _ => None,
        })
        .collect();
    assert_eq!(
        cue.len(),
        1,
        "one complete current cue, no appended framework ring"
    );
    assert_eq!(cue[0].rect, face);
    assert_eq!(cue[0].radius, 3.0);
    assert!(focused.iter().any(|node| matches!(node, SceneNode::BorderRect(border) if border.z_index == LAYER_CONTENT + 1 && border.radius == 3.0)));
    assert!(cue[0].z_index > label.z_index);
    assert!(
        cue[0].z_index
            > local
                .iter()
                .find_map(|node| match node {
                    SceneNode::Image(image) => Some(image.z_index),
                    _ => None,
                })
                .unwrap()
    );
    let pressed_label = focused
        .iter()
        .find_map(|node| match node {
            SceneNode::Text(text) if text.text == "Stage" => Some(text),
            _ => None,
        })
        .unwrap();
    assert_eq!(pressed_label.position, label.position);
    let pressed = trial.pixels(&binding);
    trial.pointer(false);
    trial.frame();
    assert_eq!(clicks.get(), 1);
    assert_eq!(
        trial.image().image.as_ref().unwrap().binding.identity(),
        binding.identity()
    );
    assert_eq!(trial.image().image.as_ref().unwrap().uv.x, 0.0);
    assert_eq!(trial.tree.get_absolute_paint_rect(trial.button), Some(face));
    assert!(Arc::ptr_eq(
        &peer_local,
        &trial.harness.local_fragment(peer).unwrap()
    ));
    let released_request = trial.request();
    trial.hover_at(Point::new(62.0, 35.0));
    trial.frame();
    assert_eq!(trial.request(), released_request);
    assert_eq!(
        trial.image().image.as_ref().unwrap().binding.identity(),
        binding.identity()
    );
    let focused_hover = leaves(&trial.harness.local_fragment(trial.owner).unwrap());
    for z in [LAYER_CONTENT + 1, LAYER_FOCUS + 1] {
        let borders: Vec<_> = focused_hover
            .iter()
            .filter_map(|node| match node {
                SceneNode::BorderRect(border) if border.z_index == z => Some(border),
                _ => None,
            })
            .collect();
        assert_eq!(borders.len(), 1);
        assert_eq!(borders[0].radius, 3.0);
    }
    let focused_hover_pixels = trial.pixels(&binding);
    trial.pointer_at(true, Point::new(130.0, 35.0));
    trial.pointer_at(false, Point::new(130.0, 35.0));
    trial.frame();
    assert_eq!(
        clicks.get(),
        1,
        "the old 120px allocation is not a hit target"
    );
    let narrow = directory.join("narrow");
    std::fs::create_dir_all(&narrow).unwrap();
    for (name, pixels) in [
        ("rest", &resting),
        ("hover", &hover_pixels),
        ("pressed", &pressed),
        ("focused-hover", &focused_hover_pixels),
    ] {
        let mut file = std::fs::File::create(narrow.join(format!(
            "{}-{}x-{name}.ppm",
            if dark { "dark" } else { "light" },
            scale as u32
        )))
        .unwrap();
        write!(file, "P6\n{} {}\n255\n", width, (100.0 * scale) as u32).unwrap();
        for pixel in pixels {
            file.write_all(&pixel[..3]).unwrap();
        }
    }
    trial.require_image = false;
    trial
        .tree
        .node_mut(trial.button)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<Button>()
        .unwrap()
        .request_sdf_material(None)
        .unwrap();
    trial.frame();
    assert!(
        trial
            .harness
            .cache
            .sdf_scene_custody
            .references()
            .is_empty()
    );
    let deadline = Instant::now() + Duration::from_secs(15);
    while trial.harness.cache.sdf_material_staging.is_some() {
        assert!(Instant::now() < deadline);
        trial.frame();
    }
    assert_eq!(
        binding.availability(),
        Err(ImageBindingFailure::Unregistered)
    );
    println!(
        "V3 narrow {} {scale}x: F={face:?}, glyph_width={}, padding=11+11, hover/press/focus outlines radius3, real enter/leave and stable pair/custody/hit/retirement PASS",
        if dark { "dark" } else { "light" },
        run.width
    );
}

#[test]
fn canonical_button_sdf_v3_reference_e_pixels_are_stable() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/stage-v3-hover-rounding/pixels");
    std::fs::create_dir_all(&directory).unwrap();
    for (dark, scale) in [(false, 1.0), (false, 2.0), (true, 1.0), (true, 2.0)] {
        let (mut trial, clicks, peer_id) = ReferenceETrial::new(dark, scale, 120.0, false);
        let button = trial.button;
        let owner = trial.owner;
        let resting_binding = trial.settle(false);
        trial.require_image = true;
        let face = trial.tree.get_absolute_paint_rect(button).unwrap();
        assert_eq!(face, RectF::new(20.0, 20.0, 120.0, 30.0));
        let peer_local = trial.harness.local_fragment(peer_id).unwrap();
        let resting = trial.pixels(&resting_binding);
        let stable = trial.request();
        for _ in 0..8 {
            trial.frame();
        }
        assert_eq!(
            trial.request(),
            stable,
            "grain cannot churn material revisions"
        );
        assert_eq!(
            trial.image().image.unwrap().binding.identity(),
            resting_binding.identity()
        );
        assert_eq!(
            resting,
            trial.pixels(&resting_binding),
            "grain must not flicker between frames"
        );
        assert_eq!(trial.domains.primary_state().focus_manager.focused(), None);
        let width = (240.0 * scale) as usize;
        let sample = |pixels: &[[u8; 4]], x: f32, y: f32| {
            pixels[(y * scale) as usize * width + (x * scale) as usize]
        };
        let center = sample(&resting, 32.0, 35.0);
        if !dark {
            assert!(
                center[..3].iter().all(|value| (223..=225).contains(value)),
                "selected LightV3 resting tone: {center:?}"
            );
        }
        let edge = sample(&resting, 20.5, 35.0);
        assert!(
            edge[0] + 5 < center[0],
            "material perimeter exists without FocusCue"
        );
        // Broad illumination is constant along each of these interior rows.
        // Include every physical pixel; one logical row can quantize flat at 2x.
        let grain_range = ((28.0 * scale) as usize..(43.0 * scale) as usize)
            .map(|y| {
                let row = &resting
                    [y * width + (30.0 * scale) as usize..y * width + (46.0 * scale) as usize];
                row.iter().map(|pixel| pixel[0]).max().unwrap()
                    - row.iter().map(|pixel| pixel[0]).min().unwrap()
            })
            .max()
            .unwrap();
        assert!(
            (1..=3).contains(&grain_range),
            "subtle deterministic face grain: {grain_range}"
        );
        assert!(
            sample(&resting, 80.0, 52.0)[0] < sample(&resting, 80.0, 60.0)[0],
            "finite contact shadow must remain visible outside F"
        );
        trial.pointer(true);
        trial.frame();
        let press_request = trial.request();
        assert_ne!(press_request.revision, stable.revision);
        assert_eq!(press_request.basis_revision, stable.basis_revision);
        assert_eq!(trial.image().requested_revision, press_request.revision);
        assert_eq!(trial.image().image.as_ref().unwrap().uv.x, 0.5);
        let pressed_binding = trial.image().image.unwrap().binding;
        assert_eq!(
            pressed_binding.identity(),
            resting_binding.identity(),
            "first warm Paint selects Pressed from the already admitted pair"
        );
        let pressed = trial.pixels(&pressed_binding);
        let pressed_center = sample(&pressed, 32.0, 35.0);
        if !dark {
            assert!(
                pressed_center[..3]
                    .iter()
                    .all(|value| (216..=218).contains(value)),
                "selected LightV3 pressed tone: {pressed_center:?}"
            );
            assert!((6..=8).contains(&(center[0] - pressed_center[0])));
        }
        assert!(
            pressed_center[0] + 2 < center[0],
            "pressed face is visibly depressed"
        );
        assert!(
            sample(&pressed, 80.0, 22.5)[0] < sample(&pressed, 80.0, 47.5)[0],
            "pressed relief must remain concave"
        );
        assert_eq!(clicks.get(), 0);
        trial.pointer(false);
        trial.frame();
        assert_eq!(trial.image().requested_revision, trial.request().revision);
        assert_eq!(trial.image().image.as_ref().unwrap().uv.x, 0.0);
        let released = trial.image().image.unwrap().binding;
        assert_eq!(
            released.identity(),
            resting_binding.identity(),
            "first release Paint uses Rest without a new generation"
        );
        assert_eq!(clicks.get(), 1);
        let release_pixels = trial.pixels(&released);
        for y in 24..46 {
            for x in 25..135 {
                assert_eq!(
                    sample(&resting, x as f32, y as f32),
                    sample(&release_pixels, x as f32, y as f32),
                    "same material UV after regeneration"
                );
            }
        }
        assert_eq!(trial.tree.get_absolute_paint_rect(button), Some(face));
        assert!(Arc::ptr_eq(
            &peer_local,
            &trial.harness.local_fragment(peer_id).unwrap()
        ));
        assert!(leaves(&trial.harness.local_fragment(owner).unwrap()).iter()
            .any(|node| matches!(node, SceneNode::Text(text) if text.text == "Stage" && text.font_size == 13.0)));

        // A different authored basis cannot borrow either cell of this pair.
        // An actual unsubmitted compiled plan keeps its old generation alive.
        let old_plan = DrawPlanBuilder::new().build_multi(
            &trial.scenes,
            trial.compositor.snapshot_multi(),
            &mut MeshCache::new(),
            |_| scale,
            0,
        );
        let old_compiled = trial
            .renderer
            .compile_sdf_frame(
                SdfFramePlan::new(old_plan, trial.harness.cache.sdf_scene_custody.clone()),
                None,
            )
            .unwrap()
            .unwrap();
        trial.require_image = false;
        trial
            .tree
            .node_mut(button)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<Button>()
            .unwrap()
            .request_sdf_material(Some(if dark {
                ButtonSdfRestingProfile::LightV3
            } else {
                ButtonSdfRestingProfile::DarkV3
            }))
            .unwrap();
        trial.frame();
        assert_ne!(trial.request().basis_revision, stable.basis_revision);
        assert!(
            trial.harness.cache.sdf_paint_inputs.as_ref().unwrap()[&owner]
                .image
                .is_none(),
            "changed basis has no cross-basis last-good cell before admission"
        );
        assert!(
            !leaves(&trial.harness.local_fragment(owner).unwrap())
                .iter()
                .any(|node| matches!(node, SceneNode::Image(_)))
        );
        assert_eq!(resting_binding.availability(), Ok(()));
        let next_basis = trial.settle(false);
        assert_ne!(next_basis.identity(), resting_binding.identity());
        assert_eq!(
            resting_binding.availability(),
            Ok(()),
            "old CPU plan still owns custody"
        );
        drop(old_compiled);
        trial.require_image = true;
        let deadline = Instant::now() + Duration::from_secs(15);
        while resting_binding.availability().is_ok() {
            assert!(Instant::now() < deadline);
            trial.frame();
        }
        assert_eq!(next_basis.availability(), Ok(()));
        trial.require_image = false;
        trial
            .tree
            .node_mut(button)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<Button>()
            .unwrap()
            .request_sdf_material(None)
            .unwrap();
        trial.frame();
        assert!(
            trial
                .harness
                .cache
                .sdf_scene_custody
                .references()
                .is_empty()
        );
        let deadline = Instant::now() + Duration::from_secs(15);
        while trial.harness.cache.sdf_material_staging.is_some() {
            assert!(Instant::now() < deadline);
            trial.frame();
        }
        assert_eq!(
            released.availability(),
            Err(ImageBindingFailure::Unregistered)
        );
        assert_eq!(
            next_basis.availability(),
            Err(ImageBindingFailure::Unregistered)
        );
        for (name, pixels) in [("rest", &resting), ("pressed", &pressed)] {
            use std::io::Write;
            let mut file = std::fs::File::create(directory.join(format!(
                "{}-{}x-{name}.ppm",
                if dark { "dark" } else { "light" },
                scale as u32
            )))
            .unwrap();
            write!(file, "P6\n{} {}\n255\n", width, (100.0 * scale) as u32).unwrap();
            for pixel in pixels {
                file.write_all(&pixel[..3]).unwrap();
            }
        }
        println!(
            "V3 {} {}x: rest {center:?}, perimeter {edge:?}, grain range {grain_range}, pressed {pressed_center:?}; authentic pixels, stable UV/revision, real press/release and retirement PASS",
            if dark { "dark" } else { "light" },
            scale
        );
        verify_narrow_stage(dark, scale, &directory);
    }
}

#[test]
fn canonical_button_sdf_v3_press_release_publication_trace() {
    use crate::renderer::image_binding::ImageBindingIdentity;
    use crate::renderer::sdf_material_status::{SdfMaterialRevision, SdfMaterialStatus};
    use serde_json::json;

    struct Trace {
        start: Instant,
        frame: usize,
        revisions: Vec<(SdfMaterialRevision, bool)>,
        completions: Vec<(ImageBindingIdentity, Box<dyn Fn() -> bool>)>,
        pair_identity: Option<ImageBindingIdentity>,
        rows: Vec<serde_json::Value>,
    }

    impl Trace {
        fn record(&mut self, trial: &ReferenceETrial, transition: &str, phase: &str) {
            let button = trial
                .tree
                .node(trial.button)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<Button>()
                .unwrap();
            let request = button.sdf_request_snapshot();
            if let Some(request) = request {
                if !self
                    .revisions
                    .iter()
                    .any(|(revision, _)| *revision == request.revision)
                {
                    self.revisions.push((request.revision, request.pressed));
                }
            }
            let cache = &trial.harness.cache;
            let selected = cache
                .selected_sdf_materials
                .as_ref()
                .and_then(|selected| selected.get(&trial.owner))
                .and_then(Option::as_ref);
            let image = cache
                .sdf_paint_inputs
                .as_ref()
                .and_then(|inputs| inputs.get(&trial.owner))
                .and_then(|input| input.image.as_ref());
            let selected_pressed = image.map(|image| image.uv.x == 0.5);
            let row = json!({
                "transition": transition, "phase": phase, "frame": self.frame,
                "elapsed_ms": self.start.elapsed().as_secs_f64() * 1000.0,
                "monotonic": format!("{:?}", Instant::now()),
                "button_state": format!("{:?}", button.state),
                "keyboard_pressed": button.keyboard_pulse_active.get(),
                "request_revision": request.map(|request| format!("{:?}", request.revision)),
                "basis_revision": request.map(|request| format!("{:?}", request.basis_revision)),
                "request_pressed": request.map(|request| request.pressed),
                "selected_revision": selected.map(|selected| format!("{:?}", selected.key().revision())),
                "selected_pressed": selected_pressed,
                "image": image.map(|image| format!("{:?}", image.binding.identity())),
                "uv": image.map(|image| format!("{:?}", image.uv)),
                "generations": cache.sdf_material_staging.as_ref().map_or(0, |staging| staging.retained_generation_count()),
                "needs_followup": cache.sdf_material_staging.as_ref().is_some_and(|staging| staging.needs_followup()),
            });
            println!("SDF_TRACE {row}");
            self.rows.push(row);
        }
    }

    // The existing canonical hook brackets real preparation/submission. These
    // timestamps are CPU observations, never GPU execution/display timestamps.
    fn preparation(renderer: &mut WgpuRenderer, tree: &WidgetTree, cache: &mut RetainedSceneCache) {
        let current = cache.current_sdf_frame_inputs(tree);
        println!(
            "SDF_PREP begin {:?} requests={:?}",
            Instant::now(),
            current
                .iter()
                .map(|input| (input.key.revision(), input.request_revision, input.pressed))
                .collect::<Vec<_>>()
        );
        prepare_canonical_sdf_materials(renderer, tree, cache);
        println!(
            "SDF_PREP end {:?} generations={} followup={}",
            Instant::now(),
            cache
                .sdf_material_staging
                .as_ref()
                .map_or(0, |staging| staging.retained_generation_count()),
            cache
                .sdf_material_staging
                .as_ref()
                .is_some_and(|staging| staging.needs_followup())
        );
    }

    fn frame(
        trial: &mut ReferenceETrial,
        trace: &mut Trace,
        transition: &str,
        view: &wgpu::TextureView,
        cancel: bool,
    ) -> bool {
        trace.frame += 1;
        trace.record(trial, transition, "frame_begin");
        test_begin_frame_layout_tracking();
        let target = trial
            .renderer
            .custom_render_target_snapshot(trial.surface)
            .unwrap();
        let focused = trial.domains.primary_state().focus_manager.focused();
        let mode = trial.domains.primary_state().keyboard_mode;
        let mut triggers = Vec::new();
        let outcome = build_canonical_scene_reusing(
            &mut trial.tree,
            trial.root,
            Constraints::tight(Size::new(240.0, 100.0)),
            &trial.theme,
            &mut trial.renderer,
            &crate::core::icons::builtin_registry(),
            trial.harness.frame_time_ms,
            0.0,
            &mut trial.harness.transition_layer,
            &mut trial.harness.active_layout_transitions,
            None,
            trial.scale,
            Some(target),
            &mut trial.harness.custom_render_presentation_bindings,
            None,
            None,
            false,
            &mut triggers,
            TooltipSceneInput::Explicit(None),
            focused,
            mode,
            None,
            false,
            &mut trial.harness.recycled_scene,
            &mut trial.harness.cache,
            Some(GestureSceneAccess {
                domains: &mut trial.domains,
                window: WindowId::PRIMARY,
                router: &mut trial.router,
                fusion: &mut trial.fusion,
            }),
            Some(preparation),
        );
        if let Some(scene) = outcome.scene {
            trial.scenes.insert(trial.surface, scene);
        }
        trial.harness.frame_time_ms += 16;
        trace.record(trial, transition, "paint_end");
        println!(
            "SDF_FRAME_DEMAND frame={} needs_next_frame={}",
            trace.frame, outcome.needs_next_frame
        );
        trial.renderer.drain_pending_image_registrations();
        let followup = trial
            .harness
            .cache
            .admit_sdf_materials_after_paint(&mut trial.renderer, &trial.tree);
        let current = trial.harness.cache.current_sdf_frame_inputs(&trial.tree);
        let admitted = trial
            .harness
            .cache
            .sdf_material_staging
            .as_ref()
            .map(|staging| staging.publications_before_paint(&mut trial.renderer, &current))
            .unwrap_or_default();
        println!(
            "SDF_ADMISSION {:?} frame={} followup={} current={:?}",
            Instant::now(),
            trace.frame,
            followup,
            admitted
                .iter()
                .map(|(publication, identity)| (publication.key().revision(), identity))
                .collect::<Vec<_>>()
        );
        trace.record(trial, transition, "admission_end");
        let mut current_image = false;
        if let Some(input) = trial
            .harness
            .cache
            .sdf_paint_inputs
            .as_ref()
            .and_then(|inputs| inputs.get(&trial.owner))
            .cloned()
        {
            let image = input
                .image
                .as_ref()
                .expect("a warmed transition cannot have a blank material");
            assert_eq!(image.binding.availability(), Ok(()));
            if let Some(identity) = trace.pair_identity {
                assert_eq!(
                    image.binding.identity(),
                    identity,
                    "warm endpoint selection must not create/admit another texture"
                );
            } else {
                trace.pair_identity = Some(image.binding.identity());
            }
            if trial.require_image {
                assert_eq!(
                    trial
                        .harness
                        .cache
                        .sdf_material_staging
                        .as_ref()
                        .unwrap()
                        .retained_generation_count(),
                    1
                );
                assert!(
                    !followup,
                    "warm UV selection has no preparation/admission follow-up"
                );
            }
            let publication = trial.harness.cache.selected_sdf_materials.as_ref().unwrap()
                [&trial.owner]
                .as_ref()
                .unwrap();
            assert_eq!(publication.key(), &input.key);
            assert!(
                matches!(publication.status(), SdfMaterialStatus::Ready { binding }
                if binding.identity() == image.binding.identity())
            );
            assert!(
                trial
                    .harness
                    .cache
                    .sdf_scene_custody
                    .has_reference(&input.key, image.binding.identity())
            );
            if let Some(request) = trial
                .tree
                .node(trial.button)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<Button>()
                .unwrap()
                .sdf_request_snapshot()
            {
                assert_eq!(input.requested_revision, request.revision);
                current_image = input.key.revision() == request.basis_revision
                    && input.requested_revision == request.revision;
                assert_eq!(
                    image.uv.x,
                    if request.pressed { 0.5 } else { 0.0 },
                    "first legal warm Paint selects the current endpoint"
                );
                assert!(
                    current_image,
                    "a warm press cannot wait for another admission"
                );
            }
            let plan = DrawPlanBuilder::new().build_multi(
                &trial.scenes,
                trial.compositor.snapshot_multi(),
                &mut MeshCache::new(),
                |_| trial.scale,
                0,
            );
            let compiled = trial
                .renderer
                .compile_sdf_frame(
                    SdfFramePlan::new(plan, trial.harness.cache.sdf_scene_custody.clone()),
                    None,
                )
                .unwrap()
                .unwrap();
            assert!(
                compiled
                    .plan()
                    .surface_compiled_data(trial.surface)
                    .unwrap()
                    .frame_batches
                    .batches
                    .iter()
                    .any(|batch| batch.key.pipeline == PipelineId::Image
                        && batch.key.texture_id == Some(image.binding.identity().texture_id())
                        && batch.key.image_generation
                            == Some(image.binding.identity().generation()))
            );
            trace.record(trial, transition, "image_assembled");
            if cancel {
                drop(compiled);
                trace.record(trial, transition, "compiled_cancelled");
            } else {
                let completed = compiled
                    .submit_headless_for_test(&trial.renderer, trial.surface, view)
                    .unwrap();
                trace
                    .completions
                    .push((image.binding.identity(), Box::new(completed)));
                trace.record(trial, transition, "sampling_submitted");
            }
        } else if trial.require_image {
            panic!("warm request lost its selected material");
        }
        trial
            .renderer
            .gpu_resources()
            .device
            .poll(wgpu::PollType::Poll)
            .unwrap();
        trace.completions.retain(|(identity, complete)| {
            if complete() {
                println!(
                    "SDF_COMPLETION {:?} frame={} sampled={identity:?}",
                    Instant::now(),
                    trace.frame
                );
                false
            } else {
                true
            }
        });
        assert!(
            trial
                .harness
                .cache
                .sdf_material_staging
                .as_ref()
                .is_none_or(|staging| staging.retained_generation_count() <= 2)
        );
        trace.record(trial, transition, "frame_end");
        current_image
    }

    fn until_current(
        trial: &mut ReferenceETrial,
        trace: &mut Trace,
        name: &str,
        event_at: Instant,
        pressed: bool,
        view: &wgpu::TextureView,
    ) -> ImageBinding {
        let first_frame = trace.frame;
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            assert!(
                Instant::now() < deadline,
                "{name}: bounded observation expired"
            );
            let current = frame(trial, trace, name, view, false);
            assert_eq!(trial.request().pressed, pressed);
            if current {
                println!(
                    "SDF_TRANSITION {}",
                    json!({"transition": name,
                    "frames": trace.frame - first_frame,
                    "event_to_current_submitted_ms": event_at.elapsed().as_secs_f64() * 1000.0,
                    "binding": format!("{:?}", trial.image().image.as_ref().unwrap().binding.identity())})
                );
                return trial.image().image.unwrap().binding;
            }
            std::thread::yield_now();
        }
    }

    fn route(
        trial: &mut ReferenceETrial,
        trace: &mut Trace,
        name: &str,
        raw: RawInputEvent,
    ) -> Instant {
        let at = Instant::now();
        println!("SDF_INPUT {:?} {name} raw={raw:?}", at);
        trace.record(trial, name, "event_before");
        let mut events = Vec::new();
        trial.fusion.process_raw_with_gesture_sessions(
            raw,
            InteractionDomainId::PRIMARY,
            &mut trial.domains.primary_state_mut().gesture_registry,
            &trial.tree,
            None,
            &mut events,
        );
        trial.fusion.flush_with_gesture_sessions(&mut events);
        assert!(!events.is_empty());
        for input in events {
            if !dispatch_engine_action(
                input.event(),
                &mut trial.bindings,
                &mut trial.router,
                &mut trial.tree,
                trial.root,
                trial.domains.primary_state_mut(),
                trial.renderer.text_engine_mut(),
                None,
            ) {
                trial.router.route_session_input_event(
                    &mut trial.tree,
                    input,
                    Some(trial.root),
                    trial.renderer.text_engine_mut(),
                    None,
                    trial.domains.primary_state_mut(),
                    &mut trial.bindings,
                );
            }
        }
        trace.record(trial, name, "event_after");
        println!(
            "SDF_EVENT_RETURN {name} elapsed_ms={}",
            at.elapsed().as_secs_f64() * 1000.0
        );
        at
    }

    fn pointer(trial: &mut ReferenceETrial, trace: &mut Trace, name: &str, down: bool) -> Instant {
        route(
            trial,
            trace,
            name,
            RawInputEvent::PointerButton {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state: if down {
                    RawButtonState::Pressed
                } else {
                    RawButtonState::Released
                },
                position: Point::new(80.0, 35.0),
            },
        )
    }

    fn key(trial: &mut ReferenceETrial, trace: &mut Trace, name: &str, down: bool) -> Instant {
        route(
            trial,
            trace,
            name,
            RawInputEvent::Key {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: KeyCode::Enter,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                state: if down { KeyState::Down } else { KeyState::Up },
                repeat: false,
                modifiers: Modifiers::default(),
            },
        )
    }

    let mut trace = Trace {
        start: Instant::now(),
        frame: 0,
        revisions: Vec::new(),
        completions: Vec::new(),
        pair_identity: None,
        rows: Vec::new(),
    };
    let mut renderer =
        pollster::block_on(WgpuRenderer::new_headless()).expect("real V3 GPU required");
    let bounds = RectF::new(0.0, 0.0, 240.0, 100.0);
    let mut compositor = Compositor::new(bounds);
    let surface = compositor.create_surface(0, bounds, SceneKey::BASE);
    renderer
        .register_headless_render_target(surface, (480, 200), 2.0)
        .unwrap();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(
            Flex::column()
                .with_padding(EdgeInsets::all(20.0))
                .with_spacing(16.0)
                .with_align_items(Alignment::Start)
                .with_background(Color::from_hex(0xF2F2F2)),
        ),
        None,
        0,
    );
    tree.set_overflow(root, OverflowMode::Clip);
    let holder = tree.add_child(
        root,
        Box::new(Container::empty().with_width(120.0).with_height(30.0)),
        None,
        0,
    );
    let clicks = Rc::new(Cell::new(0));
    let click_times = Rc::new(RefCell::new(Vec::new()));
    let count = clicks.clone();
    let times = click_times.clone();
    let mut button = Button::with_text("Stage").on_click(move || {
        count.set(count.get() + 1);
        times.borrow_mut().push(Instant::now());
    });
    button
        .request_sdf_material(Some(ButtonSdfRestingProfile::LightV3))
        .unwrap();
    let button = tree.add_child(holder, Box::new(button), None, 0);
    let owner = tree.node(button).unwrap().id;
    let peer = tree.add_child(root, Box::new(Label::new("Peer")), None, 0);
    let peer_owner = tree.node(peer).unwrap().id;
    let mut trial = ReferenceETrial {
        renderer,
        compositor,
        surface,
        tree,
        root,
        button,
        owner,
        domains: InteractionDomains::new(),
        router: EventRouter::new(),
        fusion: InputFusion::new(),
        bindings: BindingRegistry::new(),
        harness: RetainedSceneTestHarness::new(),
        scenes: HashMap::new(),
        theme: Theme::light(),
        scale: 2.0,
        require_image: false,
    };
    let gpu = trial.renderer.gpu_resources();
    let output = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("V3 latency genuine sampled scene"),
        size: wgpu::Extent3d {
            width: 480,
            height: 200,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: gpu.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = output.create_view(&Default::default());
    let cold = Instant::now();
    let initial = until_current(&mut trial, &mut trace, "cold-rest", cold, false, &view);
    trial.require_image = true;
    let face = trial.tree.get_absolute_paint_rect(button).unwrap();
    assert_eq!(face, RectF::new(20.0, 20.0, 120.0, 30.0));
    let peer_local = trial.harness.local_fragment(peer_owner).unwrap();
    let root_local = trial
        .harness
        .local_fragment(trial.tree.node(root).unwrap().id)
        .unwrap();

    let down = pointer(&mut trial, &mut trace, "warm-pointer-down", true);
    assert_eq!(clicks.get(), 0);
    let pressed = until_current(
        &mut trial,
        &mut trace,
        "warm-pointer-down",
        down,
        true,
        &view,
    );
    for _ in 0..3 {
        frame(&mut trial, &mut trace, "held", &view, false);
    }
    assert_eq!(
        trial.image().image.unwrap().binding.identity(),
        pressed.identity()
    );
    let up = pointer(&mut trial, &mut trace, "warm-pointer-up", false);
    assert_eq!(clicks.get(), 1, "click precedes any release-frame GPU work");
    println!(
        "SDF_CLICK pointer-up delay_ms={}",
        click_times.borrow()[0].duration_since(up).as_secs_f64() * 1000.0
    );
    let released = until_current(&mut trial, &mut trace, "warm-pointer-up", up, false, &view);
    for _ in 0..2 {
        assert!(frame(
            &mut trial,
            &mut trace,
            "release-stable",
            &view,
            false
        ));
    }

    pointer(&mut trial, &mut trace, "rapid-down", true);
    frame(&mut trial, &mut trace, "rapid-down-frame-A", &view, false);
    assert_eq!(trial.image().key.revision(), trial.request().basis_revision);
    assert_eq!(trial.image().requested_revision, trial.request().revision);
    assert_eq!(
        trial.image().image.as_ref().unwrap().binding.identity(),
        released.identity(),
        "rapid warm Down selects the preadmitted pair immediately"
    );
    assert_eq!(trial.image().image.as_ref().unwrap().uv.x, 0.5);
    let rapid_up = pointer(&mut trial, &mut trace, "rapid-up", false);
    assert_eq!(clicks.get(), 2);
    until_current(&mut trial, &mut trace, "rapid-up", rapid_up, false, &view);
    for _ in 0..2 {
        assert!(frame(
            &mut trial,
            &mut trace,
            "rapid-release-stable",
            &view,
            false
        ));
    }
    pointer(&mut trial, &mut trace, "same-intake-down", true);
    let immediate_up = pointer(&mut trial, &mut trace, "same-intake-up", false);
    assert_eq!(clicks.get(), 3);
    until_current(
        &mut trial,
        &mut trace,
        "same-intake-up",
        immediate_up,
        false,
        &view,
    );

    trial.router.request_focus_with_text_engine(
        &mut trial.tree,
        owner,
        trial.domains.primary_state_mut(),
        Some(trial.renderer.text_engine_mut()),
    );
    assert_eq!(
        trial.domains.primary_state().focus_manager.focused(),
        Some(owner)
    );
    let keyboard_down = key(&mut trial, &mut trace, "keyboard-down", true);
    until_current(
        &mut trial,
        &mut trace,
        "keyboard-down",
        keyboard_down,
        true,
        &view,
    );
    assert_eq!(clicks.get(), 3);
    let keyboard_up = key(&mut trial, &mut trace, "keyboard-up", false);
    assert_eq!(clicks.get(), 4);
    until_current(
        &mut trial,
        &mut trace,
        "keyboard-up",
        keyboard_up,
        false,
        &view,
    );
    let cancelled_down = key(&mut trial, &mut trace, "cancel-key-down", true);
    until_current(
        &mut trial,
        &mut trace,
        "cancel-key-down",
        cancelled_down,
        true,
        &view,
    );
    let cancelled = Instant::now();
    handle_window_focus_changed(
        &mut trial.domains,
        &mut trial.router,
        &mut trial.tree,
        WindowId::PRIMARY,
        false,
        trial.renderer.text_engine_mut(),
    )
    .unwrap();
    trace.record(&trial, "window-cancel", "event_after");
    until_current(
        &mut trial,
        &mut trace,
        "window-cancel",
        cancelled,
        false,
        &view,
    );
    key(&mut trial, &mut trace, "cancel-late-key-up", false);
    assert_eq!(clicks.get(), 4, "cancelled key release cannot click");
    frame(&mut trial, &mut trace, "compiled-cancel", &view, true);
    assert!(!trial.request().pressed);
    assert_eq!(trial.tree.get_absolute_paint_rect(button), Some(face));
    assert!(Arc::ptr_eq(
        &peer_local,
        &trial.harness.local_fragment(peer_owner).unwrap()
    ));
    assert!(Arc::ptr_eq(
        &root_local,
        &trial
            .harness
            .local_fragment(trial.tree.node(root).unwrap().id)
            .unwrap()
    ));
    assert!(leaves(&trial.harness.local_fragment(owner).unwrap()).iter()
        .any(|node| matches!(node, SceneNode::Text(text) if text.text == "Stage" && text.font_size == 13.0)));

    trial.require_image = false;
    trial
        .tree
        .node_mut(button)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<Button>()
        .unwrap()
        .request_sdf_material(None)
        .unwrap();
    frame(&mut trial, &mut trace, "withdraw", &view, false);
    assert!(
        trial
            .harness
            .cache
            .sdf_scene_custody
            .references()
            .is_empty()
    );
    let deadline = Instant::now() + Duration::from_secs(15);
    while trial.harness.cache.sdf_material_staging.is_some() || !trace.completions.is_empty() {
        assert!(
            Instant::now() < deadline,
            "certified cleanup did not finish"
        );
        frame(&mut trial, &mut trace, "retire", &view, false);
        std::thread::yield_now();
    }
    assert_eq!(
        initial.availability(),
        Err(ImageBindingFailure::Unregistered)
    );
    assert_eq!(
        released.availability(),
        Err(ImageBindingFailure::Unregistered)
    );
    let directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/stage-v3-hover-rounding");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(
        directory.join("trace.json"),
        serde_json::to_vec_pretty(&trace.rows).unwrap(),
    )
    .unwrap();
    println!(
        "SDF_TRACE_COMPLETE frames={} clicks={} all_sampling_callbacks_observed=true native_present_unproven=true",
        trace.frame,
        clicks.get()
    );
}

#[test]
fn canonical_button_default_relief_comparison() {
    use crate::core::appearance::ButtonPaintCase;
    use crate::core::theme::DensityMode;
    use std::io::Write;

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/button-relief-evidence")
        .join(format!("run-{stamp}"));
    std::fs::create_dir_all(&directory).unwrap();
    let mut manifest = std::fs::File::create(directory.join("frames.tsv")).unwrap();
    writeln!(
        manifest,
        "theme\tscale\tstate\tstage\tapply\trollback\tfile"
    )
    .unwrap();
    println!(
        "Button relief actual GPU comparison: {}",
        directory.display()
    );
    let states = [
        "rest",
        "hover-apply",
        "pressed-apply",
        "pressed-rollback",
        "pressed-stage",
        "released",
        "focus-apply",
        "disabled-defaults",
    ];
    let write_ppm = |path: &std::path::Path, width: u32, height: u32, pixels: &[[u8; 4]]| {
        assert_eq!(pixels.len(), (width * height) as usize);
        let mut file = std::fs::File::create(path).unwrap();
        write!(file, "P6\n{width} {height}\n255\n").unwrap();
        for pixel in pixels {
            file.write_all(&pixel[..3]).unwrap();
        }
    };
    for dark in [false, true] {
        for scale in [1.0, 2.0] {
            let name = if dark { "dark" } else { "light" };
            let (mut trial, stage_clicks, apply_id) = ReferenceETrial::new(dark, scale, 84.0, true);
            trial.theme = if dark {
                Theme::dark_with_density(DensityMode::Intermediate30)
            } else {
                Theme::light_with_density(DensityMode::Intermediate30)
            };
            crate::replace_widget!(
                trial.tree,
                trial.root,
                Flex::row()
                    .with_padding(EdgeInsets::all(8.0))
                    .with_spacing(8.0)
                    .with_wrap()
                    .with_align_items(Alignment::Start)
                    .with_background(Color::from_hex(if dark { 0x242424 } else { 0xF2F2F2 }))
            );
            let apply = trial.tree.find_node_by_widget_id(apply_id).unwrap();
            let apply_label = trial
                .tree
                .add_child(apply, Box::new(Label::new("Apply")), None, 0);
            let apply_clicks = Rc::new(Cell::new(0));
            let observed = apply_clicks.clone();
            crate::replace_widget!(
                trial.tree,
                apply,
                Button::new(apply_label).on_click(move || observed.set(observed.get() + 1))
            );
            let rollback =
                trial
                    .tree
                    .add_child(trial.root, Box::new(Button::new(NodeId(0))), None, 2);
            let rollback_label =
                trial
                    .tree
                    .add_child(rollback, Box::new(Label::new("Rollback")), None, 0);
            let rollback_clicks = Rc::new(Cell::new(0));
            let observed = rollback_clicks.clone();
            crate::replace_widget!(
                trial.tree,
                rollback,
                Button::new(rollback_label).on_click(move || observed.set(observed.get() + 1))
            );
            let rollback_id = trial.tree.widget_id_for_node(rollback).unwrap();
            let binding = trial.settle(false);
            trial.require_image = true;
            let geometry = [trial.button, apply, rollback]
                .map(|node| trial.tree.get_absolute_paint_rect(node).unwrap());
            assert_eq!(geometry[0].size(), Size::new(84.0, 30.0));
            for face in geometry {
                assert!(face.width > 0.0 && face.height > 0.0);
                assert!(face.x >= 0.0 && face.y >= 0.0);
                assert!(face.x + face.width <= 240.0 && face.y + face.height <= 100.0);
            }
            let center =
                |face: RectF| Point::new(face.x + face.width * 0.5, face.y + face.height * 0.5);
            let stage_pos = center(geometry[0]);
            let apply_pos = center(geometry[1]);
            let rollback_pos = center(geometry[2]);
            let (width, height) = ((240.0 * scale) as u32, (100.0 * scale) as u32);
            let mut contact = vec![[0_u8; 4]; (width * height * states.len() as u32) as usize];
            for (index, state) in states.into_iter().enumerate() {
                match state {
                    "hover-apply" => trial.hover_at(apply_pos),
                    "pressed-apply" => trial.pointer_at(true, apply_pos),
                    "pressed-rollback" => {
                        trial.pointer_at(false, apply_pos);
                        assert_eq!(apply_clicks.get(), 1);
                        trial.hover_at(rollback_pos);
                        trial.pointer_at(true, rollback_pos);
                    }
                    "pressed-stage" => {
                        trial.pointer_at(false, rollback_pos);
                        assert_eq!(rollback_clicks.get(), 1);
                        trial.hover_at(stage_pos);
                        trial.pointer_at(true, stage_pos);
                    }
                    "released" => {
                        trial.pointer_at(false, stage_pos);
                        assert_eq!(stage_clicks.get(), 1);
                        trial.hover_at(Point::new(238.0, 98.0));
                    }
                    "focus-apply" => {
                        trial.router.request_focus_for_widget(
                            &mut trial.tree,
                            apply_id,
                            trial.domains.primary_state_mut(),
                        );
                    }
                    "disabled-defaults" => {
                        trial.tree.request_widget_enabled(apply, false).unwrap();
                        trial.tree.request_widget_enabled(rollback, false).unwrap();
                        let settled =
                            crate::core::widget_availability::apply_pending_widget_availability(
                                &mut trial.tree,
                                &mut trial.router,
                                &mut trial.fusion,
                                trial.domains.primary_state_mut(),
                                &mut trial.bindings,
                                trial.renderer.text_engine_mut(),
                            );
                        assert!(settled.rejected.is_empty());
                        assert_eq!(settled.changed.len(), 2);
                    }
                    _ => {}
                }
                trial.frame();
                assert_eq!(
                    [trial.button, apply, rollback]
                        .map(|node| trial.tree.get_absolute_paint_rect(node).unwrap()),
                    geometry,
                    "visual state must preserve all three canonical allocations"
                );
                assert_eq!(
                    trial.image().image.as_ref().unwrap().binding.identity(),
                    binding.identity()
                );
                assert_eq!(
                    trial.image().image.as_ref().unwrap().uv.x,
                    if state == "pressed-stage" { 0.5 } else { 0.0 }
                );
                for (node, owner, pressed_state) in [
                    (apply, apply_id, "pressed-apply"),
                    (rollback, rollback_id, "pressed-rollback"),
                ] {
                    let button = trial
                        .tree
                        .node(node)
                        .unwrap()
                        .widget
                        .as_any()
                        .downcast_ref::<Button>()
                        .unwrap();
                    assert!(
                        button.sdf_request_snapshot().is_none(),
                        "ordinary controls use their default paint route"
                    );
                    let appearance = button.resolved_appearance().unwrap();
                    let expected = if state == "disabled-defaults" {
                        ButtonPaintCase::Disabled
                    } else if state == pressed_state {
                        ButtonPaintCase::Pressed
                    } else if state == "hover-apply" && node == apply {
                        ButtonPaintCase::Hovered
                    } else {
                        ButtonPaintCase::Resting
                    };
                    assert_eq!(appearance.paint_case(), expected);
                    if state == "focus-apply" && node == apply {
                        assert!(appearance.request().input.framework().focus_cue_visible());
                    }
                    assert!(
                        !leaves(&trial.harness.local_fragment(owner).unwrap())
                            .iter()
                            .any(|node| matches!(node, SceneNode::Image(_)))
                    );
                }
                assert_eq!(
                    trial
                        .domains
                        .primary_state()
                        .pointer_capture_manager
                        .is_any_captured(),
                    state.starts_with("pressed-")
                );
                let pixels = trial.pixels(&binding);
                let filename = format!("{name}-{scale}x-{state}.ppm");
                write_ppm(&directory.join(&filename), width, height, &pixels);
                writeln!(
                    manifest,
                    "{name}\t{scale}\t{state}\t{:?}\t{:?}\t{:?}\t{filename}",
                    geometry[0], geometry[1], geometry[2]
                )
                .unwrap();
                let column = index % 4;
                let row = index / 4;
                for y in 0..height as usize {
                    let destination =
                        (row * height as usize + y) * width as usize * 4 + column * width as usize;
                    contact[destination..destination + width as usize]
                        .copy_from_slice(&pixels[y * width as usize..(y + 1) * width as usize]);
                }
            }
            write_ppm(
                &directory.join(format!("{name}-{scale}x-contact.ppm")),
                width * 4,
                height * 2,
                &contact,
            );
            assert_eq!(stage_clicks.get(), 1);
            assert_eq!(apply_clicks.get(), 1);
            assert_eq!(rollback_clicks.get(), 1);
            trial.require_image = false;
            trial
                .tree
                .node_mut(trial.button)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<Button>()
                .unwrap()
                .request_sdf_material(None)
                .unwrap();
            trial.frame();
            assert!(
                trial
                    .harness
                    .cache
                    .sdf_scene_custody
                    .references()
                    .is_empty()
            );
            let deadline = Instant::now() + Duration::from_secs(15);
            while trial.harness.cache.sdf_material_staging.is_some() {
                assert!(Instant::now() < deadline);
                trial.frame();
            }
            assert_eq!(
                binding.availability(),
                Err(ImageBindingFailure::Unregistered)
            );
        }
    }
}
