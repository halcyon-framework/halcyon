use super::*;
use crate::model::dropdown_menu::dropdown_menu_handle;
use crate::model::menu_item::MenuItem;
use crate::widgets::dropdown_menu::DropdownMenu;

#[test]
fn dropdown_sdf_v3_real_custody_capture_and_pixels_light_dark_1x_2x() {
    let artifact = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "target/qualification/dropdown-metal",
    );
    std::fs::create_dir_all(&artifact).unwrap();
    for (dark, scale) in [(false, 1.0), (false, 2.0), (true, 1.0), (true, 2.0)] {
        let bounds = RectF::new(0.0, 0.0, 240.0, 140.0);
        let theme = if dark { Theme::dark() } else { Theme::light() };
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(
                Flex::column()
                    .with_padding(EdgeInsets::all(20.0))
                    .with_align_items(Alignment::Start),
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
        let (handle, sink) = dropdown_menu_handle();
        let mut menu = DropdownMenu::new(handle.clone(), "Actions").with_sdf_trigger();
        menu.set_actions(vec![MenuItem::ActionRow {
            id: 1,
            label: "Commands".into(),
            icon: None,
            shortcut: None,
            disabled: false,
            submenu: Some(vec![MenuItem::ActionRow {
                id: 7,
                label: "Command".into(),
                icon: None,
                shortcut: None,
                disabled: false,
                submenu: None,
            }]),
        }]);
        let menu = tree.add_child(holder, Box::new(menu), None, 0);
        let owner = tree.node(menu).unwrap().id;
        let peer = tree.add_child(root, Box::new(Label::new("Unchanged peer")), None, 0);
        let peer_owner = tree.node(peer).unwrap().id;
        let mut trial = ReferenceETrial::with_tree(tree, root, menu, bounds, theme, scale);
        assert_eq!(
            trial.renderer.gpu_resources().adapter.get_info().backend,
            wgpu::Backend::Metal
        );
        let binding = trial.settle(false);
        let request = trial.request();
        assert_eq!(
            request.profile,
            if dark {
                ButtonSdfRestingProfile::DarkV3
            } else {
                ButtonSdfRestingProfile::LightV3
            }
        );
        assert!(!request.pressed, "open is not a fabricated press");
        let input = trial.image();
        let image = input
            .image
            .as_ref()
            .expect("actual admitted Image, not fallback");
        assert_eq!(image.binding.identity(), binding.identity());
        assert!(
            trial
                .harness
                .cache
                .sdf_scene_custody
                .has_reference(&input.key, binding.identity())
        );
        assert!(leaves(&trial.harness.local_fragment(owner).unwrap()).iter().any(|node|
            matches!(node, SceneNode::Image(image) if image.texture_source == ImageTextureSource::Admitted(binding.identity()))));
        let peer_fragment = trial.harness.local_fragment(peer_owner).unwrap();
        let geometry = trial.tree.get_absolute_paint_rect(menu).unwrap();
        assert_eq!(geometry, RectF::new(20.0, 20.0, 120.0, 30.0));
        let rest = trial.pixels(&binding);
        trial.pointer(true);
        trial.pointer(false);
        assert!(handle.borrow().is_open());
        assert_eq!(
            trial.domains.primary_state().keyboard_mode,
            KeyboardAuthorityMode::Capture
        );
        let opened_binding = trial.settle(false);
        assert_eq!(
            binding.identity(),
            opened_binding.identity(),
            "open uses the same real resting V3 material"
        );
        assert_eq!(trial.request(), request);
        trial.hover_at(Point::new(30.0, 62.0));
        trial.settle(false);
        assert_eq!(
            handle.borrow().surface().level_count(),
            2,
            "real nested surface, one root session"
        );
        let open = trial.pixels(&opened_binding);
        assert_ne!(
            rest, open,
            "truthful open accent and actual popup alter real pixels"
        );
        assert_eq!(trial.tree.get_absolute_paint_rect(menu), Some(geometry));
        assert!(Arc::ptr_eq(
            &peer_fragment,
            &trial.harness.local_fragment(peer_owner).unwrap()
        ));
        assert!(trial.router.handle_engine_action(
            &mut trial.tree,
            crate::runtime::actions::ActionId::RELEASE_CAPTURE,
            Some(root),
            trial.domains.primary_state_mut(),
            trial.renderer.text_engine_mut(),
            None
        ));
        trial.settle(false);
        assert!(!handle.borrow().is_open());
        assert_eq!(sink.get(), None);
        for (state, pixels) in [("rest", rest), ("open", open)] {
            use std::io::Write;
            let mut file = std::fs::File::create(artifact.join(format!(
                "{}-{}x-{state}.ppm",
                if dark { "dark" } else { "light" },
                scale as u32
            )))
            .unwrap();
            write!(
                file,
                "P6\n{} {}\n255\n",
                (bounds.width * scale) as u32,
                (bounds.height * scale) as u32
            )
            .unwrap();
            for pixel in pixels {
                file.write_all(&pixel[..3]).unwrap();
            }
        }
        trial.tree.remove_node(menu);
        trial.frame();
        assert!(
            !trial
                .harness
                .cache
                .sdf_scene_custody
                .references()
                .iter()
                .any(|(key, _)| key.owner() == owner)
        );
        println!(
            "DropdownMenu {:?} DPR {scale}: real ready Image, exact custody/owner, Capture, unchanged resting revision and retirement",
            request.profile
        );
    }
}
