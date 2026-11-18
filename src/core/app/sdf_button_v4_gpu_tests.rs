use super::*;
use crate::core::paint::{LAYER_CONTENT, LAYER_FOCUS};
use crate::renderer::sdf_material_status::{
    ChampagneV4Basis, SdfMaterialSource, SdfMaterialStatus, SdfMaterialUnavailableCause,
};

fn preparations(trial: &ReferenceETrial) -> u64 {
    trial
        .harness
        .cache
        .sdf_material_staging
        .as_ref()
        .unwrap()
        .preparation_totals_for_test()
        .0
}

fn enter_key(trial: &mut ReferenceETrial, down: bool, repeat: bool) {
    let time = Instant::now();
    let event = if down {
        FusedInputEvent::KeyDown {
            window_id: WindowId::PRIMARY,
            time,
            key_code: KeyCode::Enter,
            physical_key: PhysicalKeyCode::Enter,
            reservation: None,
            modifiers: Modifiers::default(),
            repeat,
        }
    } else {
        FusedInputEvent::KeyUp {
            window_id: WindowId::PRIMARY,
            time,
            key_code: KeyCode::Enter,
            physical_key: PhysicalKeyCode::Enter,
            reservation: None,
            modifiers: Modifiers::default(),
        }
    };
    trial.router.route_input_event(
        &mut trial.tree,
        event,
        Some(trial.root),
        trial.renderer.text_engine_mut(),
        None,
        trial.domains.primary_state_mut(),
        &mut trial.bindings,
    );
}

fn set_enabled(trial: &mut ReferenceETrial, enabled: bool) {
    trial
        .tree
        .request_widget_enabled(trial.button, enabled)
        .unwrap();
    let result = crate::core::widget_availability::apply_pending_widget_availability(
        &mut trial.tree,
        &mut trial.router,
        &mut trial.fusion,
        trial.domains.primary_state_mut(),
        &mut trial.bindings,
        trial.renderer.text_engine_mut(),
    );
    assert_eq!(result.changed.len(), 1);
    assert!(result.rejected.is_empty());
}

fn save_frame(
    trial: &mut ReferenceETrial,
    binding: &ImageBinding,
    directory: &std::path::Path,
    state: &str,
    face: RectF,
    label_position: Point,
) -> Vec<[u8; 4]> {
    let material = trial.image();
    let status = trial.harness.cache.selected_sdf_materials.as_ref().unwrap()[&trial.owner]
        .as_ref()
        .unwrap();
    assert_eq!(status.key(), &material.key);
    assert_eq!(
        status.status(),
        &SdfMaterialStatus::Ready {
            binding: binding.clone()
        }
    );
    assert_eq!(material.key.metrics().final_logical_rect, face);
    assert_eq!(trial.tree.get_absolute_paint_rect(trial.button), Some(face));
    let local = leaves(&trial.harness.local_fragment(trial.owner).unwrap());
    let images: Vec<_> = local
        .iter()
        .filter_map(|node| match node {
            SceneNode::Image(image) => Some(image),
            _ => None,
        })
        .collect();
    assert_eq!(images.len(), 1);
    assert_eq!(
        images[0].texture_source,
        ImageTextureSource::Admitted(binding.identity())
    );
    assert_eq!(images[0].z_index, LAYER_CONTENT);
    let label = local
        .iter()
        .find_map(|node| match node {
            SceneNode::Text(text) if text.text == "Stage" => Some(text),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        (label.position, label.color),
        (label_position, Color::from_hex(0x0A1117).into())
    );
    assert!(label.z_index > images[0].z_index);
    let pixels = trial.pixels(binding);
    let scale = trial.scale;
    let width = (240.0 * scale) as usize;
    let height = (100.0 * scale) as usize;
    // The center lies well inside the opaque surface, so dark pixels here are glyph ink.
    let ink = ((face.y + 7.0) * scale) as usize..((face.y + 23.0) * scale) as usize;
    assert!(
        ink.into_iter().any(|y| {
            let left = ((face.x + face.width * 0.32) * scale) as usize;
            let right = ((face.x + face.width * 0.68) * scale) as usize;
            pixels[y * width + left..y * width + right]
                .iter()
                .any(|p| p[0] < 80 && p[1] < 80)
        }),
        "expected dark glyph ink on the physical {state} face"
    );
    let mut ppm = format!("P6\n{width} {height}\n255\n").into_bytes();
    ppm.extend(pixels.iter().flat_map(|pixel| pixel[..3].iter().copied()));
    std::fs::write(directory.join(format!("{scale}x-{state}.ppm")), ppm).unwrap();
    pixels
}

#[test]
fn canonical_button_sdf_champagne_v4_states_and_custody() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/champagne-v4");
    std::fs::create_dir_all(&directory).unwrap();
    for scale in [1.0, 2.0] {
        let (mut trial, clicks, peer) = ReferenceETrial::new(true, scale, 120.0, false);
        let adapter = trial.renderer.headless_adapter_for_test();
        #[cfg(target_os = "macos")]
        assert_eq!(adapter.backend, wgpu::Backend::Metal);
        assert_ne!(adapter.device_type, wgpu::DeviceType::Cpu);
        eprintln!(
            "ChampagneV4 {scale}x on {:?}: {}",
            adapter.backend, adapter.name
        );
        let request_profile = |tree: &mut WidgetTree, node| {
            tree.node_mut(node)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<Button>()
                .unwrap()
                .request_sdf_material(Some(ButtonSdfRestingProfile::ChampagneV4))
                .unwrap();
        };
        request_profile(&mut trial.tree, trial.button);
        let rest = trial.settle(false);
        let rest_request = trial.request();
        assert_eq!(
            rest_request.source,
            SdfMaterialSource::ChampagneV4(ChampagneV4Basis::Rest)
        );
        let rect = trial.tree.get_absolute_paint_rect(trial.button).unwrap();
        assert_eq!(rect, RectF::new(20.0, 20.0, 120.0, 30.0));
        let position = leaves(&trial.harness.local_fragment(trial.owner).unwrap())
            .iter()
            .find_map(|node| match node {
                SceneNode::Text(t) => Some(t.position),
                _ => None,
            })
            .unwrap();
        let peer_fragment = trial.harness.local_fragment(peer).unwrap();
        let rest_pixels = save_frame(&mut trial, &rest, &directory, "rest", rect, position);
        let pixel = |pixels: &[[u8; 4]], x: f32, y: f32| {
            pixels[(y * scale) as usize * (240.0 * scale) as usize + (x * scale) as usize]
        };
        // A radius-3 corner would cover this pixel. Radius 8 leaves it outside F's ink.
        assert_eq!(
            pixel(&rest_pixels, 21.0, 21.0),
            pixel(&rest_pixels, 10.0, 10.0)
        );
        assert_ne!(
            pixel(&rest_pixels, 25.0, 22.0),
            pixel(&rest_pixels, 10.0, 10.0)
        );
        for (sample_y, lo, hi) in [
            (23.0, (0.0, 0xF1D1A0), (0.22, 0xEBC597)),
            (33.0, (0.22, 0xEBC597), (0.66, 0xD3A776)),
            (48.0, (0.66, 0xD3A776), (1.0, 0xC69662)),
        ] {
            let center_y = ((sample_y * scale).floor() + 0.5) / scale;
            let fraction = ((center_y - rect.y) / rect.height - lo.0) / (hi.0 - lo.0);
            let low = Color::from_hex(lo.1);
            let high = Color::from_hex(hi.1);
            let expected = [(low.r, high.r), (low.g, high.g), (low.b, high.b)].map(|(a, b)| {
                (crate::core::scene::linear_to_srgb(a + (b - a) * fraction) * 255.0).round() as u8
            });
            let actual = pixel(&rest_pixels, 117.0, sample_y);
            assert!(
                expected
                    .into_iter()
                    .zip(actual)
                    .all(|(a, b)| a.abs_diff(b) <= 2),
                "linear gradient at {scale}x y={sample_y}: {actual:?} vs {expected:?}"
            );
        }

        let count = preparations(&trial);
        trial.hover_at(Point::new(80.0, 35.0));
        let hover = trial.settle(false);
        assert_ne!(hover.identity(), rest.identity());
        assert_eq!(preparations(&trial), count + 1);
        let hover_request = trial.request();
        assert_eq!(
            hover_request.source,
            SdfMaterialSource::ChampagneV4(ChampagneV4Basis::Hover)
        );
        assert!(hover_request.basis_revision > rest_request.basis_revision);
        let hover_pixels = save_frame(&mut trial, &hover, &directory, "hover", rect, position);
        assert!(pixel(&hover_pixels, 43.0, 24.0)[1] > pixel(&rest_pixels, 43.0, 24.0)[1] + 3);
        assert_eq!(
            pixel(&hover_pixels, 117.0, 24.0),
            pixel(&rest_pixels, 117.0, 24.0)
        );

        let warm_count = preparations(&trial);
        trial.frame();
        assert_eq!(trial.request(), hover_request);
        assert_eq!(preparations(&trial), warm_count);
        assert_eq!(trial.image().image.unwrap().binding, hover);
        trial.pointer(true);
        trial.frame();
        let pressed = trial.image().image.unwrap();
        assert_eq!(pressed.binding.identity(), hover.identity());
        assert_eq!(pressed.uv.x, 0.5);
        assert_eq!(trial.request().basis_revision, hover_request.basis_revision);
        assert!(trial.request().revision > hover_request.revision);
        assert_eq!(clicks.get(), 0);
        assert_eq!(
            trial
                .domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE),
            Some(trial.owner)
        );
        let pressed_pixels = save_frame(&mut trial, &hover, &directory, "pressed", rect, position);
        assert!(pixel(&pressed_pixels, 117.0, 46.0)[0] + 8 < pixel(&hover_pixels, 117.0, 46.0)[0]);
        trial.pointer(false);
        trial.frame();
        assert_eq!(trial.image().image.unwrap().uv.x, 0.0);
        assert_eq!(clicks.get(), 1);
        assert_eq!(preparations(&trial), warm_count);

        trial.router.request_focus_for_widget(
            &mut trial.tree,
            trial.owner,
            trial.domains.primary_state_mut(),
        );
        enter_key(&mut trial, true, false);
        trial.frame();
        let image = trial.image().image.unwrap();
        assert_eq!(
            (image.binding.identity(), image.uv.x),
            (hover.identity(), 0.5)
        );
        let focused = leaves(&trial.harness.local_fragment(trial.owner).unwrap());
        assert!(
            focused
                .iter()
                .any(|node| matches!(node, SceneNode::BorderRect(cue)
            if cue.z_index == LAYER_FOCUS + 1 && cue.rect == rect))
        );
        save_frame(
            &mut trial,
            &hover,
            &directory,
            "keyboard-focus-pressed",
            rect,
            position,
        );
        enter_key(&mut trial, true, true);
        assert_eq!(clicks.get(), 1);
        enter_key(&mut trial, false, false);
        trial.frame();
        assert_eq!(trial.image().image.unwrap().uv.x, 0.0);
        assert_eq!(clicks.get(), 2);
        assert_eq!(preparations(&trial), warm_count);
        assert!(Arc::ptr_eq(
            &peer_fragment,
            &trial.harness.local_fragment(peer).unwrap()
        ));

        trial.pointer(true);
        trial.hover_at(Point::new(239.0, 99.0));
        trial.pointer_at(false, Point::new(239.0, 99.0));
        trial.frame();
        assert_eq!(clicks.get(), 2);
        assert_eq!(trial.image().image.unwrap().uv.x, 0.0);
        assert_eq!(preparations(&trial), warm_count);
        // Hover resolves again on the first uncaptured move after release.
        trial.hover_at(Point::new(238.0, 98.0));
        let exited = trial.settle(false);
        assert_eq!(
            trial.request().source,
            SdfMaterialSource::ChampagneV4(ChampagneV4Basis::Rest)
        );
        assert_ne!(exited.identity(), hover.identity());

        enter_key(&mut trial, true, false);
        trial.pointer(true);
        set_enabled(&mut trial, false);
        let disabled = trial.settle(false);
        assert_eq!(
            trial.request().source,
            SdfMaterialSource::ChampagneV4(ChampagneV4Basis::Disabled)
        );
        assert_eq!(
            trial.image().image.unwrap().uv,
            RectF::new(0.0, 0.0, 1.0, 1.0)
        );
        assert_eq!(
            trial
                .domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE),
            None
        );
        assert_ne!(
            trial.domains.primary_state().focus_manager.focused(),
            Some(trial.owner)
        );
        trial.hover_at(Point::new(80.0, 35.0));
        trial.pointer(true);
        trial.pointer(false);
        enter_key(&mut trial, false, false);
        enter_key(&mut trial, true, false);
        enter_key(&mut trial, false, false);
        trial.frame();
        assert_eq!(clicks.get(), 2);
        assert_eq!(trial.image().image.unwrap().binding, disabled);
        let disabled_pixels = save_frame(
            &mut trial, &disabled, &directory, "disabled", rect, position,
        );
        assert!(pixel(&disabled_pixels, 43.0, 24.0)[1] + 3 < pixel(&rest_pixels, 43.0, 24.0)[1]);

        set_enabled(&mut trial, true);
        trial.hover_at(Point::new(239.0, 99.0));
        let enabled = trial.settle(false);
        assert_ne!(enabled.identity(), disabled.identity());
        trial.pixels(&enabled);
        let holder = trial.tree.children(trial.root)[0];
        crate::replace_widget!(
            trial.tree,
            holder,
            Container::empty().with_width(144.0).with_height(30.0)
        );
        trial.tree.mark_layout_dirty(trial.root);
        let resized = trial.settle(false);
        assert_ne!(resized.identity(), enabled.identity());
        assert_eq!(trial.image().key.owner(), trial.owner);
        assert_eq!(trial.image().key.metrics().final_logical_rect.width, 144.0);
        trial.pixels(&resized);

        let retired = trial.owner;
        trial.tree.remove_node(trial.button);
        trial.button = trial
            .tree
            .add_child(holder, Box::new(Button::with_text("Stage")), None, 0);
        trial.owner = trial.tree.node(trial.button).unwrap().id;
        request_profile(&mut trial.tree, trial.button);
        let remounted = trial.settle(false);
        assert_ne!(trial.owner, retired);
        assert_ne!(remounted.identity(), resized.identity());
        assert_eq!(trial.image().key.owner(), trial.owner);
        assert_eq!(trial.image().key.metrics().surface_id, trial.surface);

        trial.router.request_focus_for_widget(
            &mut trial.tree,
            trial.owner,
            trial.domains.primary_state_mut(),
        );
        trial
            .renderer
            .unregister_render_target(trial.surface)
            .unwrap();
        trial
            .renderer
            .register_headless_render_target(trial.surface, (360, 150), 1.5)
            .unwrap();
        trial.scale = 1.5;
        trial.frame();
        let fallback = trial.image();
        assert_eq!(fallback.key.metrics().scale_factor, 1.5);
        assert!(fallback.image.is_none());
        assert!(matches!(
            trial.harness.cache.selected_sdf_materials.as_ref().unwrap()[&trial.owner]
                .as_ref()
                .unwrap()
                .status(),
            SdfMaterialStatus::Unavailable {
                cause: SdfMaterialUnavailableCause::UnsupportedScale
            }
        ));
        let local = leaves(&trial.harness.local_fragment(trial.owner).unwrap());
        assert!(
            local
                .iter()
                .any(|node| matches!(node, SceneNode::Text(text) if text.text == "Stage"))
        );
        assert!(local.iter().any(
            |node| matches!(node, SceneNode::BorderRect(cue) if cue.z_index == LAYER_FOCUS + 1)
        ));
        assert!(
            !local
                .iter()
                .any(|node| matches!(node, SceneNode::Image(_) | SceneNode::GradientRect(_)))
        );
    }
}
