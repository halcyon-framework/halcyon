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
                if input.key.revision() == request.revision {
                    if let Some(image) = &input.image {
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
        assert!(
            data.frame_batches
                .batches
                .iter()
                .any(|batch| batch.key.pipeline == PipelineId::Image
                    && batch.key.texture_id == Some(binding.identity().texture_id())
                    && batch.key.image_generation == Some(binding.identity().generation()))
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
        let time = Instant::now();
        let pos = Point::new(80.0, 35.0);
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

#[test]
fn canonical_button_sdf_v3_reference_e_pixels_are_stable() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/4e-button-v3");
    std::fs::create_dir_all(&directory).unwrap();
    for (dark, scale) in [(false, 1.0), (false, 2.0), (true, 1.0), (true, 2.0)] {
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
            Box::new(Container::empty().with_width(120.0).with_height(30.0)),
            None,
            0,
        );
        let clicks = Rc::new(Cell::new(0));
        let count = clicks.clone();
        let mut button = Button::with_text("Stage").on_click(move || count.set(count.get() + 1));
        button
            .request_sdf_material(Some(if dark {
                ButtonSdfRestingProfile::DarkV3
            } else {
                ButtonSdfRestingProfile::LightV3
            }))
            .unwrap();
        let button = tree.add_child(holder, Box::new(button), None, 0);
        let owner = tree.node(button).unwrap().id;
        let peer = tree.add_child(root, Box::new(Label::new("Peer")), None, 0);
        let peer_id = tree.node(peer).unwrap().id;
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
            theme: if dark { Theme::dark() } else { Theme::light() },
            scale,
            require_image: false,
        };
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
        let pressed_binding = trial.settle(true);
        let pressed = trial.pixels(&pressed_binding);
        let pressed_center = sample(&pressed, 32.0, 35.0);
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
        let released = trial.settle(false);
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
    }
}
