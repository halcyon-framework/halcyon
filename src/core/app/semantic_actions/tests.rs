use super::*;
use crate::{
    core::{
        app::{Screen, ScreenHost},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        theme::Theme,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
    },
    model::{dropdown_menu::dropdown_menu_handle, menu_item::MenuItem, menu_model::MenuModel},
    utils::id::WidgetInternalId,
};
use std::rc::Rc;

#[path = "hal425c_presentation_tests.rs"]
mod hal425c_presentation_tests;

// Exercise the actual application reducer and composed widgets in this
// existing App owner. The native-primary registration/settlement is private
// framework authority; it is not a new consumer or production test endpoint.
#[allow(dead_code)]
mod records_command_consumer {
    use crate as halcyon;
    include!("../../../../examples/records_workspace.rs");

    #[cfg(target_os = "macos")]
    #[test]
    fn tab_chrome_records_workspace_light_dark_normal_constrained_actual_metal() {
        use crate::{
            compositor::{Compositor, SceneKey, SurfaceId},
            core::scene::{SceneGraph, SceneNode},
            renderer::{DrawPlanBuilder, mesh_cache::MeshCache, wgpu_renderer::WgpuRenderer},
        };
        use std::{
            collections::HashMap,
            io::Write,
            sync::{
                Arc,
                atomic::{AtomicBool, Ordering},
            },
        };
        fn read_compiled_surface(renderer: &WgpuRenderer, compiled: &crate::renderer::MultiTargetDrawPlan, surface_id: SurfaceId) -> Option<Vec<u8>> {
            let gpu = renderer.gpu_resources();
            let descriptor = compiled.get_target(surface_id).expect("compiled target descriptor");
            let (width, height) = descriptor.physical_size;
            let output = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label:                          Some("SPEC-HAL-359 output"),
                size:                           wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count:                1,
                sample_count:                   1,
                dimension:                      wgpu::TextureDimension::D2,
                format:                         gpu.format,
                usage:                          wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats:                   &[],
                texture_binding_view_dimension: None,
            });
            let render = renderer.encode_compiled_target_for_test(compiled, surface_id, &output.create_view(&wgpu::TextureViewDescriptor::default()))?;

            let unpadded_bytes_per_row = width * 4;
            let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label:              Some("SPEC-HAL-359 readback"),
                size:               u64::from(padded_bytes_per_row * height),
                usage:              wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut copy = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("SPEC-HAL-359 copy"),
            });
            copy.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture:   &output,
                    mip_level: 0,
                    origin:    wgpu::Origin3d::ZERO,
                    aspect:    wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset:         0,
                        bytes_per_row:  Some(padded_bytes_per_row),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            renderer.submit_compiled_target_for_test(render);
            gpu.queue.submit([copy.finish()]);

            let done = Arc::new(AtomicBool::new(false));
            let succeeded = Arc::new(AtomicBool::new(false));
            let done_for_callback = done.clone();
            let succeeded_for_callback = succeeded.clone();
            let slice = readback.slice(..);
            slice.map_async(wgpu::MapMode::Read, move |result| {
                succeeded_for_callback.store(result.is_ok(), Ordering::Release);
                done_for_callback.store(true, Ordering::Release);
            });
            while !done.load(Ordering::Acquire) {
                let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            }
            assert!(succeeded.load(Ordering::Acquire), "SPEC-HAL-359 readback failed");

            let mapped = slice.get_mapped_range().expect("mapped readback range");
            let mut rgba = Vec::with_capacity((width * height * 4) as usize);
            for row in 0..height as usize {
                let start = row * padded_bytes_per_row as usize;
                let end = start + unpadded_bytes_per_row as usize;
                for pixel in mapped[start..end].chunks_exact(4) {
                    match gpu.format {
                        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                            rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
                        }
                        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {
                            rgba.extend_from_slice(pixel);
                        }
                        format => panic!("unsupported SPEC-HAL-359 target format {format:?}"),
                    }
                }
            }
            drop(mapped);
            readback.unmap();
            Some(rgba)
        }

        fn named_button(s: &Scenario, node: NodeId, name: &str) -> Option<WidgetHandle<Button>> {
            if s.tree
                .node(node)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<Button>()
                .is_some_and(|b| b.text.as_deref() == Some(name))
            {
                return s.tree.widget_handle(node).ok();
            }
            s.tree.children(node).into_iter().find_map(|child| named_button(s, child, name))
        }
        fn gradient_count(nodes: &[SceneNode], wanted: &crate::core::paint::GradientDef) -> usize {
            nodes
                .iter()
                .map(|node| match node {
                    SceneNode::GradientRect(g) => usize::from(&g.gradient == wanted),
                    SceneNode::Clip(n) => gradient_count(&n.children, wanted),
                    SceneNode::RetainedFragment(n) => gradient_count(&n.children, wanted),
                    SceneNode::Scroll(n) => gradient_count(&n.children, wanted),
                    SceneNode::Layer(n) => gradient_count(&n.children, wanted),
                    _ => 0,
                })
                .sum()
        }
        fn has_text(nodes: &[SceneNode], text: &str) -> bool {
            nodes.iter().any(|node| match node {
                SceneNode::Text(t) => t.text == text,
                SceneNode::Clip(n) => has_text(&n.children, text),
                SceneNode::RetainedFragment(n) => has_text(&n.children, text),
                SceneNode::Scroll(n) => has_text(&n.children, text),
                SceneNode::Layer(n) => has_text(&n.children, text),
                _ => false,
            })
        }
        fn without_text(nodes: &[SceneNode], label: &str) -> Vec<SceneNode> {
            nodes
                .iter()
                .filter_map(|node| {
                    let mut node = node.clone();
                    match &mut node {
                        SceneNode::Text(t) if t.text == label => return None,
                        SceneNode::Clip(n) => n.children = without_text(&n.children, label),
                        SceneNode::RetainedFragment(n) => n.children = Arc::from(without_text(&n.children, label)),
                        SceneNode::Scroll(n) => n.children = without_text(&n.children, label),
                        SceneNode::Layer(n) => n.children = without_text(&n.children, label),
                        _ => {}
                    }
                    Some(node)
                })
                .collect()
        }
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let output = std::env::temp_dir().join(format!("halcyon-tab-chrome-workspace-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&output).unwrap();
        eprintln!("tab_chrome_workspace evidence_dir={}", output.display());
        for (dark, theme_name) in [(false, "light"), (true, "dark")] {
            for (width, allocation_name) in [(1100u32, "normal"), (700u32, "constrained")] {
                let height = 850u32;
                let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).expect("actual ordinary Metal adapter");
                assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
                let viewport = RectF::new(0.0, 0.0, width as f32, height as f32);
                let mut compositor = Compositor::new(viewport);
                let surface = compositor.create_surface(0, viewport, SceneKey::BASE);
                renderer.register_headless_render_target(surface, (width, height), 1.0).unwrap();
                let mut s = Scenario::new();
                s.allocation = Size::new(width as f32, height as f32);
                s.settle();
                let close_before = s.screen.borrow().mounted.as_ref().unwrap().documents.close_handle(TabId(1)).unwrap();
                let close_node_before = s.tree.resolve_widget(&close_before).unwrap();
                if dark {
                    let toggle = named_button(&s, s.root, "Light / Dark").unwrap();
                    s.click_handle(&toggle);
                    s.settle();
                }
                assert_eq!(s.app.context.theme.is_dark(), dark);
                assert_eq!(s.tree.resolve_widget(&close_before), Ok(close_node_before), "theme replacement preserves the real Close mount");
                let render = |s: &mut Scenario, renderer: &mut WgpuRenderer, name: &str| {
                    s.assert_command_deck();
                    let published = s.rendered_scene.as_ref().expect("actual App scene publication or unchanged retained reuse");
                    let mut scene = SceneGraph::new();
                    scene.root = published.root.clone();
                    scene.clear_color = published.clear_color;
                    assert!(
                        gradient_count(&scene.root, &s.app.context.theme.tab_bar_recipe().unwrap().selected.face) >= 3,
                        "all document/view/category selected faces must publish the current theme, including the first clean replacement frame"
                    );
                    let recipe = s.app.context.theme.tab_bar_recipe().unwrap();
                    for (_, node) in s.tree.iter_nodes().filter(|(_, node)| node.widget.as_any().is::<TabBar>()) {
                        let local = s.frames.local_fragment(node.id).unwrap();
                        for material in [&recipe.selected_bevel, &recipe.selected_upper_light] {
                            assert_eq!(gradient_count(&local, material) > 0, !dark, "both actual tab axes retain Light relief and omit Dark relief");
                        }
                        if dark {
                            for shade in &recipe.adjacent_shade {
                                assert_eq!(gradient_count(&local, shade), 0, "no Dark faux adjacent shadow");
                            }
                        }
                    }
                    let without_full = name.contains("popup").then(|| {
                        let mut reference = scene.clone();
                        reference.root = without_text(&reference.root, "Full");
                        reference
                    });
                    let plan = DrawPlanBuilder::new()
                        .build_multi(&HashMap::from([(surface, scene)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| 1.0, 0)
                        .unwrap();
                    let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("real records workspace tab chrome");
                    let rgba = read_compiled_surface(renderer, &compiled, surface).unwrap();
                    assert!(rgba.chunks_exact(4).all(|p| p[3] == 255), "ordinary workspace output is opaque");
                    if let Some(reference) = without_full {
                        let (owner, deck_bottom) = {
                            let screen = s.screen.borrow();
                            let mounted = screen.mounted.as_ref().unwrap();
                            let node = s.tree.resolve_widget(&mounted.band.controls.inspection).unwrap();
                            let deck = s.tree.resolve_widget(&mounted.band_slot).unwrap();
                            (s.tree.node(node).unwrap().id, s.tree.get_absolute_paint_rect(deck).unwrap().bottom())
                        };
                        let popup = s.tree.combo_popup_input_geometry(owner).unwrap();
                        assert_eq!((popup.first_row, popup.visible_rows), (0, 2));
                        let node = s.tree.find_by_id(owner).unwrap();
                        let trigger = s.tree.get_absolute_paint_rect(node).unwrap();
                        let full = RectF::new(
                            trigger.x - popup.scroll_offset.0 + popup.rows.x,
                            trigger.y - popup.scroll_offset.1 + popup.rows.y + 24.0,
                            popup.rows.width,
                            24.0,
                        );
                        assert!(full.center().y > deck_bottom, "the Full row must really extend beyond the Toolbar viewport");
                        assert_eq!(s.tree.hit_test(full.center().x, full.center().y).unwrap().widget_id, owner);
                        let reference_plan = DrawPlanBuilder::new()
                            .build_multi(&HashMap::from([(surface, reference)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| 1.0, 0)
                            .unwrap();
                        let reference_compiled = renderer.compile_multi(&reference_plan).unwrap().expect_ready("popup glyph counterfactual");
                        let reference_rgba = read_compiled_surface(renderer, &reference_compiled, surface).unwrap();
                        let mut changed = 0;
                        for y in (full.y.max(deck_bottom + 1.0).ceil() as u32)..(full.bottom().min(height as f32).floor() as u32) {
                            for x in (full.x.max(0.0).ceil() as u32)..(full.right().min(width as f32).floor() as u32) {
                                let pixel = ((y * width + x) * 4) as usize;
                                changed += usize::from(rgba[pixel..pixel + 3] != reference_rgba[pixel..pixel + 3]);
                            }
                        }
                        assert!(changed >= 8, "the actual Full glyph must render beyond the ancestor clip: {changed} differing pixels");
                        println!("popup_full_visible {theme_name}/{allocation_name}/{name} glyph_pixels={changed} row={full:?} deck_bottom={deck_bottom}");
                    }
                    let path = output.join(format!("{theme_name}-{allocation_name}-{name}.ppm"));
                    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
                    write!(file, "P6\n{width} {height}\n255\n").unwrap();
                    for p in rgba.chunks_exact(4) {
                        file.write_all(&p[..3]).unwrap();
                    }
                    let mounted = s.screen.borrow();
                    let mounted = mounted.mounted.as_ref().unwrap();
                    let bar = s.tree.resolve_widget(&mounted.documents.close_handle(TabId(1)).unwrap()).unwrap();
                    println!(
                        "rendered {} engine_secs={:.6} command_category={} active_layout_transitions={} doc_close={:?} category={:?} deck={:?}",
                        path.display(),
                        s.elapsed,
                        s.screen.borrow().command_category.0,
                        s.frames.active_layout_transitions.active_count(),
                        s.tree.get_absolute_paint_rect(bar),
                        s.tree.get_absolute_paint_rect(s.tree.resolve_widget(&mounted.category).unwrap()),
                        s.tree.get_absolute_paint_rect(s.tree.resolve_widget(&mounted.band_slot).unwrap())
                    );
                };
                render(&mut s, &mut renderer, "clean");
                let field = s.field(false);
                let actual = s.type_text(&field, "HAL419 retained draft λ");
                s.key(KeyCode::Escape, crate::core::event::PhysicalKeyCode::Escape);
                s.settle();
                assert_eq!(s.screen.borrow().records[0].draft, actual);
                assert!(s.screen.borrow().records[0].dirty());
                let view = s.tree.children(
                    s.tree
                        .children(s.tree.resolve_widget(&s.screen.borrow().mounted.as_ref().unwrap().body).unwrap())[0],
                )[0];
                let view = s.tree.widget_handle::<TabBar>(view).unwrap();
                s.click(s.tab_point(&view, TabId(0)));
                s.settle();
                s.key(KeyCode::Down, crate::core::event::PhysicalKeyCode::ArrowDown);
                s.settle();
                let hover = s.tab_point(&view, TabId(2));
                s.raw(RawInputEvent::PointerMoved {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    device:    PointerDevice::Mouse,
                    position:  hover,
                    delta:     (1.0, 0.0),
                });
                s.settle();
                assert_eq!(s.screen.borrow().records[0].view, ViewId(0));
                render(&mut s, &mut renderer, "dirty-focus-hover");
                let close = s.screen.borrow().mounted.as_ref().unwrap().documents.close_handle(TabId(1)).unwrap();
                let point = s.center(&close);
                s.raw(RawInputEvent::PointerButton {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    device:    PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                    state:     RawButtonState::Pressed,
                    position:  point,
                });
                s.frame_now();
                render(&mut s, &mut renderer, "close-pressed");
                s.raw(RawInputEvent::PointerButton {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    device:    PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                    state:     RawButtonState::Released,
                    position:  point,
                });
                s.settle();
                assert_eq!(s.screen.borrow().records.len(), 2);
                assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
                assert_eq!(s.screen.borrow().records[0].draft, actual);

                // Real Edit popup, then ordinary keyboard focus reveal reaches the
                // secondary split occurrence in the horizontally constrained deck.
                let (combo, related, category) = {
                    let screen = s.screen.borrow();
                    let m = screen.mounted.as_ref().unwrap();
                    (m.band.controls.inspection.clone(), m.band.controls.related.clone(), m.category.clone())
                };
                s.click_handle(&combo);
                s.frame_now();
                if s.domains.primary_state().keyboard_mode == crate::core::event::KeyboardAuthorityMode::Navigation {
                    s.key(KeyCode::Enter, crate::core::event::PhysicalKeyCode::Enter);
                    s.frame_now();
                }
                assert!(s.frame_at(s.elapsed + 0.025, 0.025));
                assert!(has_text(&s.rendered_scene.as_ref().unwrap().root, "Summary"));
                assert!(has_text(&s.rendered_scene.as_ref().unwrap().root, "Full"));
                render(&mut s, &mut renderer, "edit-popup-25ms");
                let owner = s.tree.node(s.tree.resolve_widget(&combo).unwrap()).unwrap().id;
                let popup = s.tree.combo_popup_input_geometry(owner).unwrap();
                let trigger = s.tree.get_absolute_paint_rect(s.tree.resolve_widget(&combo).unwrap()).unwrap();
                let full = Point::new(
                    trigger.x - popup.scroll_offset.0 + popup.rows.x + popup.rows.width * 0.5,
                    trigger.y - popup.scroll_offset.1 + popup.rows.y + 36.0,
                );
                let records_before_popup = s.screen.borrow().records.clone();
                s.click(full);
                s.frame_now();
                assert_eq!(s.screen.borrow().inspection_detail, InspectionDetail::Full);
                assert!(s.tree.combo_popup_input_geometry(owner).is_none());
                assert_eq!(s.screen.borrow().records, records_before_popup, "the visible Full row cannot activate an underlying record/Close control");
                if s.domains.primary_state().keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
                    s.key(KeyCode::Escape, crate::core::event::PhysicalKeyCode::Escape);
                    s.frame_now();
                }
                s.settle();
                for _ in 0..2 {
                    s.key(KeyCode::Tab, crate::core::event::PhysicalKeyCode::Tab);
                    s.settle();
                }
                let related_owner = s.tree.node(s.tree.resolve_widget(&related).unwrap()).unwrap().id;
                assert_eq!(s.domains.primary_state().focus_manager.focused(), Some(related_owner));
                let records_before = s.screen.borrow().records.clone();
                s.click_handle(&related);
                s.frame_now();
                s.assert_related_open(&related);
                assert_eq!(s.screen.borrow().records, records_before);
                s.key(KeyCode::Escape, crate::core::event::PhysicalKeyCode::Escape);
                s.settle();

                let peers = s.workspace_geometry();
                let previous = s.screen.borrow().mounted.as_ref().unwrap().band.toolbar.clone();
                let t0 = s.elapsed;
                s.click(s.tab_point(&category, TabId(1)));
                assert_eq!(s.screen.borrow().command_category, CommandCategory(0));
                assert_eq!(s.frame_now(), 1, "normal category replacement publishes in the next ordinary frame");
                assert_eq!(s.elapsed, t0, "first frame does not wait past an animation duration");
                assert_eq!(s.screen.borrow().command_category, CommandCategory(1));
                assert!(s.tree.resolve_widget(&previous).is_err() && s.tree.resolve_widget(&combo).is_err());
                assert!(s.tree.layout_transition_store().has_previous());
                s.assert_workspace_geometry(&peers);
                render(&mut s, &mut renderer, "inspect-first");

                // Hit the newly mounted ordinary ComboBox at the same engine time,
                // then observe its existing 25ms reveal without a category slide.
                let (inspect_combo, split, inspect_related) = {
                    let screen = s.screen.borrow();
                    let m = screen.mounted.as_ref().unwrap();
                    (m.band.controls.inspection.clone(), m.band.controls.split_apply.clone(), m.band.controls.related.clone())
                };
                s.click_handle(&inspect_combo);
                assert_eq!(s.frame_now(), 1);
                if s.domains.primary_state().keyboard_mode == crate::core::event::KeyboardAuthorityMode::Navigation {
                    s.key(KeyCode::Enter, crate::core::event::PhysicalKeyCode::Enter);
                    s.frame_now();
                }
                assert!(s.frame_at(t0 + 0.025, 0.025));
                s.assert_workspace_geometry(&peers);
                assert!(has_text(&s.rendered_scene.as_ref().unwrap().root, "Summary"));
                assert!(has_text(&s.rendered_scene.as_ref().unwrap().root, "Full"));
                render(&mut s, &mut renderer, "inspect-25ms-popup");
                let covered_close = s.screen.borrow().mounted.as_ref().unwrap().documents.close_handle(TabId(2)).unwrap();
                let covered_node = s.tree.resolve_widget(&covered_close).unwrap();
                let covered_owner = s.tree.node(covered_node).unwrap().id;
                let covered_mount = s.tree.concrete_mount(covered_owner).unwrap();
                assert_eq!(s.button_availability(&covered_close), ActionAvailability::Enabled, "the covered clean nonactive record can really be closed");
                let target = s.center(&covered_close);
                let combo_node = s.tree.resolve_widget(&inspect_combo).unwrap();
                let combo_owner = s.tree.node(combo_node).unwrap().id;
                let popup = s.tree.combo_popup_input_geometry(combo_owner).unwrap();
                let trigger = s.tree.get_absolute_paint_rect(combo_node).unwrap();
                let full = RectF::new(
                    trigger.x - popup.scroll_offset.0 + popup.rows.x,
                    trigger.y - popup.scroll_offset.1 + popup.rows.y + 24.0,
                    popup.rows.width,
                    24.0,
                );
                assert!(full.contains(target), "Full must physically cover the real enabled Close occurrence");
                assert_eq!(s.tree.hit_test_candidate(covered_node, target).unwrap().widget_id, covered_owner);
                assert_eq!(s.tree.hit_test(target.x, target.y).unwrap().widget_id, combo_owner);
                let closed_before = s.screen.borrow().closed.clone();
                s.click(target);
                s.frame_now();
                assert!(s.tree.combo_popup_input_geometry(combo_owner).is_none(), "the actual visible Full row was selected and closed");
                assert_eq!(s.screen.borrow().inspection_detail, InspectionDetail::Full);
                assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
                assert_eq!(s.screen.borrow().records, records_before);
                assert_eq!(s.screen.borrow().closed, closed_before);
                assert_eq!(s.tree.concrete_mount(covered_owner).as_ref(), Some(&covered_mount));
                s.assert_workspace_geometry(&peers);
                println!("popup_choice_over_enabled_close {theme_name}/{allocation_name} point={target:?} full={full:?} record2_mount_preserved=true");
                s.click_handle(&inspect_combo);
                s.frame_now();
                if s.domains.primary_state().keyboard_mode == crate::core::event::KeyboardAuthorityMode::Navigation {
                    s.key(KeyCode::Enter, crate::core::event::PhysicalKeyCode::Enter);
                    s.frame_now();
                }
                assert!(s.frame_at(t0 + 0.050, 0.025));
                s.key(KeyCode::Home, crate::core::event::PhysicalKeyCode::Home);
                s.key(KeyCode::Enter, crate::core::event::PhysicalKeyCode::Enter);
                s.frame_now();
                assert_eq!(s.screen.borrow().inspection_detail, InspectionDetail::Summary);
                if s.domains.primary_state().keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
                    s.key(KeyCode::Escape, crate::core::event::PhysicalKeyCode::Escape);
                    s.frame_now();
                }
                assert!(s.frame_at(t0 + 0.350, 0.300));
                s.assert_workspace_geometry(&peers);
                assert_eq!(s.screen.borrow().records, records_before);
                render(&mut s, &mut renderer, "inspect-settled");

                assert_eq!(s.button_availability(&split), ActionAvailability::Enabled);
                let committed_before = s.screen.borrow().records[0].committed.clone();
                assert_ne!(committed_before, actual);
                s.click_handle(&split);
                s.frame_now();
                assert_eq!(s.screen.borrow().records[0].committed, actual, "Inspect split primary applies the actual active record");
                assert!(matches!(s.button_availability(&split), ActionAvailability::Disabled(_)));
                let clean_records = s.screen.borrow().records.clone();
                s.click_handle(&inspect_related);
                s.frame_now();
                s.assert_related_open(&inspect_related);
                assert_eq!(s.screen.borrow().records, clean_records, "clean disabled primary does not prevent independent Related menu");
                s.key(KeyCode::Escape, crate::core::event::PhysicalKeyCode::Escape);
                s.settle();

                let peers = s.workspace_geometry();
                s.click(s.tab_point(&category, TabId(1)));
                s.frame_now();
                s.key(KeyCode::Left, crate::core::event::PhysicalKeyCode::ArrowLeft);
                s.key(KeyCode::Enter, crate::core::event::PhysicalKeyCode::Enter);
                assert_eq!(s.frame_now(), 1);
                assert_eq!(s.screen.borrow().command_category, CommandCategory(0), "real keyboard category replacement");
                s.assert_workspace_geometry(&peers);
                for (key, physical, id) in [
                    (KeyCode::Right, crate::core::event::PhysicalKeyCode::ArrowRight, TabId(1)),
                    (KeyCode::Left, crate::core::event::PhysicalKeyCode::ArrowLeft, TabId(0)),
                ] {
                    let old = s.screen.borrow().mounted.as_ref().unwrap().band.toolbar.clone();
                    s.key(key, physical);
                    s.key(KeyCode::Enter, crate::core::event::PhysicalKeyCode::Enter);
                    assert_eq!(s.frame_now(), 1);
                    assert_eq!(s.screen.borrow().command_category, CommandCategory(id.0 as usize));
                    assert!(s.tree.resolve_widget(&old).is_err());
                    s.assert_workspace_geometry(&peers);
                    s.assert_command_deck();
                }
                render(&mut s, &mut renderer, "edit-rapid-return-first");
                let peers = s.workspace_geometry();
                let records = s.screen.borrow().records.clone();
                let active = s.screen.borrow().active;
                let mut notes = Vec::new();
                for (id, label) in [(0, "edit"), (1, "inspect")] {
                    if id == 1 {
                        s.click(s.tab_point(&category, TabId(1)));
                        s.settle();
                    }
                    let anchor = s.screen.borrow().mounted.as_ref().unwrap().band.controls.details.clone();
                    let owner = s.tree.widget_id_for_node(s.tree.resolve_widget(&anchor).unwrap()).unwrap();
                    s.router.request_focus_for_widget(&mut s.tree, owner, s.domains.primary_state_mut());
                    s.settle();
                    s.click_handle(&anchor);
                    s.settle();
                    let field = s.assert_compact_details(&anchor);
                    s.assert_workspace_geometry(&peers);
                    let note = s.type_text(&field, &format!("{label} retained category note"));
                    notes.push(note.clone());
                    s.settle();
                    assert_eq!(s.screen.borrow().group_notes[id], note);
                    render(&mut s, &mut renderer, &format!("details-{label}-note"));
                    if id == 0 {
                        s.key(KeyCode::Escape, crate::core::event::PhysicalKeyCode::Escape);
                        s.settle();
                        s.key(KeyCode::Escape, crate::core::event::PhysicalKeyCode::Escape);
                        s.settle();
                    } else {
                        s.click(Point::new(width as f32 - 8.0, 8.0));
                        s.settle();
                    }
                    assert!(s.screen.borrow().group_details.is_none());
                    assert!(s.tree.resolve_widget(&field).is_err());
                    assert_eq!(s.screen.borrow().records, records, "details dismissal cannot reach an underlying record action");
                    assert_eq!(s.screen.borrow().active, active);
                }
                assert_ne!(notes[0], notes[1]);
                assert_eq!(s.screen.borrow().group_notes, [notes[0].clone(), notes[1].clone()]);
                s.click(s.tab_point(&category, TabId(0)));
                s.settle();
                let bar = s.document_bar();
                let editor = s.screen.borrow().mounted.as_ref().unwrap().editor.clone();
                let closes = [1, 2].map(|id| s.screen.borrow().mounted.as_ref().unwrap().documents.close_handle(TabId(id)).unwrap());
                let close_nodes = closes.each_ref().map(|handle| s.tree.resolve_widget(handle).unwrap());
                let target = s.tab_point(&bar, TabId(1));
                let mut clock = Instant::now();
                s.begin_document_drag(&mut clock, TabId(2), target);
                s.frame_now();
                assert_eq!(s.screen.borrow().records, records);
                render(&mut s, &mut renderer, "document-reorder-cue");
                s.mouse_button_at(&mut clock, target, RawButtonState::Released);
                s.settle();
                assert_eq!(s.screen.borrow().records, vec![records[1].clone(), records[0].clone()]);
                assert_eq!(s.screen.borrow().active, active);
                assert!(s.tree.resolve_widget(&editor).is_ok());
                assert_eq!(closes.each_ref().map(|handle| s.tree.resolve_widget(handle).unwrap()), close_nodes);
                render(&mut s, &mut renderer, "document-reordered");
            }
        }
    }

    // Original HAL-420 mounted ownership witness, with the private App
    // availability cutoff required by the added disabled command surfaces.
    #[test]
    fn mounted_consumer_drains_actual_text_field_and_displayed_view_before_pending_record_switch() {
        use records_framework::{
            core::{
                app::{AppRoot, EngineTicker, build_scene},
                event::{FusedInputEvent, InteractionDomainState, KeyboardAuthorityMode, PointerButton, PointerDevice, WindowId},
                event_router::EventRouter,
                layout::Constraints,
                layout_transition::ActiveLayoutTransitions,
                math::{Point, Size},
                transition::TransitionLayer,
            },
            platform::font_manager_text_engine::FontManagerTextEngine,
            runtime::{actions::ActionId, binding_registry::BindingRegistry},
            widgets::screen_host::ScreenHost,
        };
        use std::{cell::RefCell, rc::Rc, time::Instant};
        struct Observed(Rc<RefCell<RecordsWorkspace>>);
        impl Screen for Observed {
            fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
                self.0.borrow_mut().mount(cx);
            }
            fn action_definitions(&self) -> &[ActionDefinition] {
                ACTIONS
            }
            fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
                self.0.borrow().evaluate_action(request, subject)
            }
            fn execute_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
                self.0.borrow_mut().execute_action(cx, request, subject)
            }
            fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
                self.0.borrow_mut().flush_pending_actions(cx);
            }
            fn take_rebuild_flag(&mut self) -> bool {
                false
            }
        }
        let screen = Rc::new(RefCell::new(RecordsWorkspace::new()));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let theme = Theme::light();
        let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
        app.push_screen(Box::new(Observed(screen.clone())));
        app.rebuild_active_view(&mut tree);
        app.flush_pending_actions_all(&mut tree);
        assert!(screen.borrow().startup_ready().unwrap());
        let mut text = FontManagerTextEngine::new();
        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::new();
        let mut fusion = crate::core::input_fusion::InputFusion::new();
        crate::core::widget_availability::apply_pending_widget_availability(
            &mut tree,
            &mut router,
            &mut fusion,
            &mut domain,
            &mut app.context.registry.binding_registry,
            &mut text,
        );
        let mut ticker = EngineTicker::new(Instant::now());
        ticker.begin_frame();
        let mut layer = TransitionLayer::new();
        let mut transitions = ActiveLayoutTransitions::new();
        let mut tooltips = Vec::new();
        build_scene(
            &mut tree,
            root,
            Constraints::tight(Size::new(860.0, 560.0)),
            &theme,
            &mut text,
            &records_framework::core::icons::builtin_registry(),
            0,
            0.016,
            &mut layer,
            &mut transitions,
            None,
            1.0,
            None,
            None,
            false,
            &mut tooltips,
            None,
            None,
            KeyboardAuthorityMode::Navigation,
        );
        let field = {
            let screen = screen.borrow();
            let editor = tree.resolve_widget(&screen.mounted.as_ref().unwrap().editor).unwrap();
            tree.widget_handle::<TextField>(*tree.children(editor).last().unwrap()).unwrap()
        };
        let field_node = tree.resolve_widget(&field).unwrap();
        let owner = tree.widget_id_for_node(field_node).unwrap();
        router.request_focus_for_widget(&mut tree, owner, &mut domain);
        assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), &mut domain, &mut text, None));
        let mut bindings = BindingRegistry::new();
        router.route_input_event(
            &mut tree,
            FusedInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                text:      " retained λ".into(),
                modifiers: Default::default(),
            },
            Some(root),
            &mut text,
            None,
            &mut domain,
            &mut bindings,
        );
        let actual = tree.read_widget(&field, |field| field.text().to_owned()).unwrap();
        assert!(actual.contains("retained λ"));
        let (view_selector, document_selector, view_choice, document_choice) = {
            let screen = screen.borrow();
            let mounted = screen.mounted.as_ref().unwrap();
            let body = tree.resolve_widget(&mounted.body).unwrap();
            let view_selector = tree.children(tree.children(body)[0])[0];
            let view_rect = tree.get_absolute_paint_rect(view_selector).unwrap();
            let close1 = tree.resolve_widget(&mounted.documents.close_handle(TabId(1)).unwrap()).unwrap();
            let close2 = tree.resolve_widget(&mounted.documents.close_handle(TabId(2)).unwrap()).unwrap();
            let document_selector = tree.parent(close2).unwrap();
            let suffix1 = tree.get_absolute_paint_rect(close1).unwrap();
            let suffix2 = tree.get_absolute_paint_rect(close2).unwrap();
            (
                view_selector,
                document_selector,
                Point::new(view_rect.center().x, view_rect.y + theme.geometry.button.height * 1.5),
                Point::new(suffix1.right() + 2.0, suffix2.center().y),
            )
        };
        // Two actual ordinary tab choices share one owner settlement. Neither
        // pointer route may apply the displayed record's view to the new record.
        for (selector, position) in [(view_selector, view_choice), (document_selector, document_choice)] {
            assert_eq!(tree.hit_test(position.x, position.y).unwrap().widget_id, tree.widget_id_for_node(selector).unwrap());
            for down in [true, false] {
                let event = if down {
                    FusedInputEvent::PointerDown {
                        window_id:   WindowId::PRIMARY,
                        time:        Instant::now(),
                        pos:         position,
                        button:      PointerButton::Primary,
                        device:      PointerDevice::Mouse,
                        click_count: 1,
                    }
                } else {
                    FusedInputEvent::PointerUp {
                        window_id: WindowId::PRIMARY,
                        time:      Instant::now(),
                        pos:       position,
                        button:    PointerButton::Primary,
                        device:    PointerDevice::Mouse,
                    }
                };
                router.route_input_event(&mut tree, event, Some(root), &mut text, None, &mut domain, &mut bindings);
            }
        }
        assert_eq!(screen.borrow().active, Some(RecordId(1)), "no intervening owner settlement");
        assert_eq!((screen.borrow().records[0].view, screen.borrow().records[1].view), (ViewId(0), ViewId(0)));
        app.flush_pending_actions_all(&mut tree);
        assert_eq!(screen.borrow().records[0].draft, actual, "actual TextField emission drains before record transition");
        assert_eq!(screen.borrow().active, Some(RecordId(2)));
        assert_eq!((screen.borrow().records[0].view, screen.borrow().records[1].view), (ViewId(1), ViewId(0)));
        assert_eq!(screen.borrow().records[0].committed, "Record 1 value");
        assert_eq!(screen.borrow().records[1].committed, "Record 2 value");
        assert_eq!(screen.borrow().records[1].draft, "Record 2 value", "pending text stays with the displayed record");
        assert_eq!(tree.resolve_widget(&field), Err(records_framework::core::widget_tree::WidgetAccessError::RetiredMount));
        screen.borrow().document_sink.set(Some(TabId(1)));
        app.flush_pending_actions_all(&mut tree);
        let screen = screen.borrow();
        let editor = tree.resolve_widget(&screen.mounted.as_ref().unwrap().editor).unwrap();
        let restored = tree.widget_handle::<TextField>(*tree.children(editor).last().unwrap()).unwrap();
        assert_eq!(tree.read_widget(&restored, |field| field.text().to_owned()).unwrap(), actual);
        assert_eq!(screen.records[0].committed, "Record 1 value");
    }

    use crate::{
        core::{
            app::{self, AppContext, AppRoot, RetainedSceneTestHarness, SceneBuildContinuation, TooltipSceneInput, anchored_popover},
            event::{InteractionDomainId, InteractionDomains, KeyCode, Modifiers, PointerButton, PointerDevice, RawButtonState, RawInputEvent, WindowId},
            event_router::EventRouter,
            input_fusion::InputFusion,
            layout::Constraints,
            math::{Point, RectF, Size},
            rect_authority::{LayoutAuthorityGuard, UpdateAuthorityGuard},
            text_engine::TextEngine,
            widget::Widget,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::screen_host::ScreenHost,
    };
    use std::{cell::RefCell, rc::Rc, time::Instant};

    struct Observed(Rc<RefCell<RecordsWorkspace>>);
    impl Screen for Observed {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            self.0.borrow_mut().mount(cx);
        }
        fn update(&mut self, tree: &mut WidgetTree) {
            self.0.borrow_mut().update(tree);
        }
        fn action_definitions(&self) -> &[ActionDefinition] {
            ACTIONS
        }
        fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
            self.0.borrow().evaluate_action(request, subject)
        }
        fn execute_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
            self.0.borrow_mut().execute_action(cx, request, subject)
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            self.0.borrow_mut().flush_pending_actions(cx);
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }

    struct Scenario {
        screen:                Rc<RefCell<RecordsWorkspace>>,
        app:                   AppRoot,
        tree:                  WidgetTree,
        topology:              NodeId,
        root:                  NodeId,
        router:                EventRouter,
        domains:               InteractionDomains,
        fusion:                InputFusion,
        text:                  FontManagerTextEngine,
        frames:                RetainedSceneTestHarness,
        ticker:                app::EngineTicker,
        elapsed:               f64,
        allocation:            Size,
        scale:                 f32,
        rendered_scene:        Option<crate::core::scene::SceneGraph>,
        last_needs_next_frame: bool,
    }
    use crate::core::widget_tree::NodeId;
    impl Scenario {
        fn new() -> Self {
            let mut tree = WidgetTree::new();
            let topology = tree.create_root(Box::new(app::window_views::WindowTopologyRoot::new()), None, 0);
            let root = tree.add_child(topology, Box::new(ScreenHost::new()), None, 0);
            anchored_popover::register_native_primary(&mut tree, root);
            let mut app = AppRoot::new(AppContext::new(Theme::light()), root);
            let screen = Rc::new(RefCell::new(RecordsWorkspace::new()));
            app.push_screen(Box::new(Observed(screen.clone())));
            let mut s = Self {
                screen,
                app,
                tree,
                topology,
                root,
                router: EventRouter::new(),
                domains: InteractionDomains::new(),
                fusion: InputFusion::new(),
                text: FontManagerTextEngine::new_with_system_ui(),
                frames: RetainedSceneTestHarness::new(),
                ticker: app::EngineTicker::new(Instant::now()),
                elapsed: 0.0,
                allocation: Size::new(1100.0, 850.0),
                scale: 1.0,
                rendered_scene: None,
                last_needs_next_frame: false,
            };
            s.app.rebuild_active_view(&mut s.tree);
            s.settle();
            s
        }
        fn reconcile(&mut self) {
            self.app
                .reconcile_anchored_popover(&mut self.tree, &mut self.router, self.domains.primary_state_mut(), &mut self.text);
        }
        fn settle(&mut self) {
            for _ in 0..4 {
                if self.frame_at(self.elapsed + 1.0, 1.0) && !self.last_needs_next_frame {
                    return;
                }
            }
            panic!(
                "ordinary native-primary consumer did not settle: status {:?}, host dirty {}, roots {:?}",
                self.screen.borrow().group_details.as_ref().map(|b| b.handle.status()),
                self.tree.node(self.root).unwrap().dirty_layout,
                self.tree
                    .children(self.root)
                    .into_iter()
                    .map(|n| (n, self.tree.get_rect(n), self.tree.node(n).unwrap().dirty_layout))
                    .collect::<Vec<_>>()
            );
        }
        fn frame_now(&mut self) -> usize {
            for attempt in 1..=4 {
                if self.frame_at(self.elapsed, 0.0) {
                    return attempt;
                }
            }
            panic!("ordinary publication did not complete at the current engine time");
        }
        fn frame_at(&mut self, now_secs: f64, dt: f32) -> bool {
            self.app.flush_pending_actions_all(&mut self.tree);
            // Same theme replacement cutoff as run.rs and ui_loop.rs.
            if self.app.context.take_theme_changed() {
                self.tree.mark_subtree_dirty(self.topology);
            }
            crate::core::widget_availability::apply_pending_widget_availability_in_root(
                &mut self.tree,
                &mut self.router,
                &mut self.fusion,
                self.domains.primary_state_mut(),
                &mut self.text,
                self.root,
                true,
            );
            self.tree
                .process_composite_choice_work(&mut self.router, self.domains.primary_state_mut(), &mut self.text, 0);
            self.reconcile();
            self.app.rebuild_active_view(&mut self.tree);
            self.reconcile();
            self.ticker.begin_frame();
            self.tree.begin_layout_transition_frame();
            self.elapsed = now_secs;
            self.frames.advance_transition_time(self.elapsed);
            let theme = self.app.context.theme.clone();
            let constraints = Constraints::tight(self.allocation);
            self.tree.observe_host_allocation(self.root, constraints, self.scale);
            let appearance = crate::core::appearance::FrameworkAppearanceSnapshot::capture_for_root(&self.domains, WindowId::PRIMARY, &self.tree, self.root);
            app::publish_framework_appearance(&mut self.tree, &mut self.frames.cache, appearance.as_ref());
            {
                let _update = UpdateAuthorityGuard::enter();
                self.frames.active_layout_transitions.cleanup_completed(&self.frames.transition_layer);
                if let Err(error) = self
                    .frames
                    .active_layout_transitions
                    .retire_stale_mounted(&self.tree, self.topology, &mut self.frames.transition_layer)
                {
                    tracing::debug!(?error, "ordinary mounted transition retirement refused unqualified history");
                }
                app::pre_layout_update_widgets_with_geometry(
                    &mut self.tree,
                    self.root,
                    dt,
                    &mut self.frames.transition_layer,
                    &theme,
                    appearance.as_ref(),
                    None,
                    Some(&self.frames.active_layout_transitions),
                    self.scale,
                );
            }
            {
                let _layout = LayoutAuthorityGuard::enter();
                let allocation = app::window_views::WindowAllocation {
                    window: WindowId::PRIMARY,
                    host: self.tree.concrete_mount(self.tree.node(self.root).unwrap().id).unwrap(),
                    root: self.root,
                    constraints,
                    scale: self.scale,
                    target: None,
                };
                app::window_views::layout_window_allocations(&mut self.tree, self.topology, &[allocation], |tree, allocation| {
                    let mut cx = crate::core::widget::LayoutContext::new(tree, &mut self.text, &theme);
                    let size = cx.layout_child(allocation.root, allocation.constraints);
                    cx.set_child_rect(allocation.root, RectF::new(0.0, 0.0, size.width, size.height));
                });
                app::post_layout_resolve_scroll_anchors(&mut self.tree);
                let focus = self.router.take_pending_focus_reveal();
                let strip = self.router.take_pending_tab_strip_reveal();
                let input = self.tree.concrete_mount(self.tree.node(self.app.active_input_root_node()).unwrap().id).unwrap();
                app::post_layout_reveal_requests(
                    &mut self.tree,
                    self.root,
                    focus,
                    strip,
                    Some(self.domains.primary_state()),
                    Some(app::TabStripRevealContext {
                        domains:    &self.domains,
                        window:     WindowId::PRIMARY,
                        input_root: &input,
                    }),
                );
                app::post_layout_sync_scroll_to_lists(&mut self.tree);
                anchored_popover::settle_geometry(&mut self.tree, self.root, self.scale);
            }
            self.app.publish_modal_composition(&mut self.tree);
            if anchored_popover::pending_publication(&self.tree, self.root) {
                return false;
            }
            let interpolated = app::prepare_layout_transition_projection_scoped(
                &mut self.tree,
                self.topology,
                &mut self.frames.active_layout_transitions,
                &mut self.frames.transition_layer,
                self.domains.primary_state().pointer_capture_manager.is_any_captured(),
                None,
                &[],
                Some(&[self.root]),
            );
            let focus = appearance
                .as_ref()
                .and_then(crate::core::appearance::FrameworkAppearanceSnapshot::active_focused_owner);
            let mode = appearance
                .as_ref()
                .map_or(crate::core::event::KeyboardAuthorityMode::Navigation, crate::core::appearance::FrameworkAppearanceSnapshot::keyboard_mode);
            let prepared = app::finish_scene_preparation(
                &mut self.tree,
                self.root,
                &theme,
                self.frames.transition_layer.timeline(),
                &mut self.text,
                self.frames.frame_time_ms,
                self.scale,
                None,
                &mut self.frames.custom_render_presentation_bindings,
                &mut self.frames.cache,
                appearance,
                focus,
                mode,
                None,
                interpolated,
                false,
            );
            let outcome = match prepared {
                SceneBuildContinuation::Deferred(outcome) => outcome,
                SceneBuildContinuation::Paint(paint) => {
                    let mut triggers = Vec::new();
                    app::resume_scene_paint(
                        paint,
                        &mut self.tree,
                        &theme,
                        &mut self.text,
                        &crate::core::icons::builtin_registry(),
                        &self.frames.transition_layer,
                        &mut triggers,
                        TooltipSceneInput::Explicit(None),
                        &mut self.frames.recycled_scene,
                        &mut self.frames.cache,
                    )
                }
            };
            if let Some(scene) = outcome.scene {
                let mut captured = crate::core::scene::SceneGraph::new();
                captured.root = scene.root.clone();
                captured.clear_color = scene.clear_color;
                self.rendered_scene = Some(captured);
                self.frames.recycled_scene = Some(scene.into_recycled_storage());
            }
            self.last_needs_next_frame = outcome.needs_next_frame;
            true
        }
        fn workspace_geometry(&self) -> Vec<(NodeId, crate::core::widget_tree::WidgetMountToken, RectF)> {
            let screen = self.screen.borrow();
            let m = screen.mounted.as_ref().unwrap();
            let mut nodes = vec![
                self.tree.resolve_widget(&m.header).unwrap(),
                self.tree.resolve_widget(&m.deck).unwrap(),
                self.tree.resolve_widget(&m.band_slot).unwrap(),
                self.tree.resolve_widget(&m.body).unwrap(),
                self.tree.resolve_widget(&m.slot).unwrap(),
                self.tree.resolve_widget(&m.editor).unwrap(),
                self.tree.resolve_widget(&m.status_bar.root).unwrap(),
                self.tree.resolve_widget(&m.category).unwrap(),
                self.tree.resolve_widget(&m.pinned_bar.strip).unwrap(),
                self.tree.resolve_widget(m.pinned_bar.action(PIN_APPLY).unwrap()).unwrap(),
                self.tree.resolve_widget(&m.application).unwrap(),
            ];
            let layout = self.tree.resolve_widget(&m.layout).unwrap();
            let close = m.documents.close_handle(TabId(screen.active.expect("active record").0)).expect("mounted document close");
            let close = self.tree.resolve_widget(&close).unwrap();
            let tab_bar = self.tree.parent(close).expect("mounted document tab bar");
            let documents = self.tree.parent(tab_bar).expect("mounted document viewport");
            assert_eq!(self.tree.parent(documents), Some(layout));
            assert!(
                self.tree
                    .node(documents)
                    .unwrap()
                    .widget
                    .as_any()
                    .is::<crate::widgets::scroll_area::ScrollArea>()
            );
            nodes.push(documents);
            nodes.push(self.tree.children(self.tree.resolve_widget(&m.body).unwrap())[0]);
            nodes
                .into_iter()
                .map(|node| (node, self.tree.concrete_mount(self.tree.node(node).unwrap().id).unwrap(), self.tree.get_absolute_paint_rect(node).unwrap()))
                .collect()
        }
        fn assert_workspace_geometry(&self, before: &[(NodeId, crate::core::widget_tree::WidgetMountToken, RectF)]) {
            for (node, mount, rect) in before {
                assert_eq!(self.tree.concrete_mount(mount.owner()).as_ref(), Some(mount), "category retains the concrete workspace peer");
                assert_eq!(self.tree.get_absolute_paint_rect(*node), Some(*rect), "category does not resize or displace workspace peers");
                assert!(self.frames.active_layout_transitions.get(mount.owner()).is_none(), "no category-induced layout transition on a retained peer");
                assert!(self.frames.interpolated_rect(mount.owner()).is_none());
            }
        }
        fn assert_command_deck(&self) {
            let screen = self.screen.borrow();
            let m = screen.mounted.as_ref().unwrap();
            let rect = |node| self.tree.get_absolute_paint_rect(node).unwrap();
            let slot = rect(self.tree.resolve_widget(&m.band_slot).unwrap());
            assert_eq!(slot.height, RecordsWorkspace::band_extent(&self.app.context.theme));
            assert_eq!(rect(self.tree.resolve_widget(&m.band.toolbar).unwrap()), slot);
            let a = rect(self.tree.resolve_widget(&m.band.controls.record_group).unwrap());
            let b = rect(self.tree.resolve_widget(&m.band.controls.options_group).unwrap());
            if screen.command_category == CommandCategory(0) {
                assert_eq!(a.y, b.y);
                assert!(a.right() <= b.x);
            } else {
                assert_eq!(a.x, b.x, "real vertical Toolbar groups are left aligned");
                assert!(a.bottom() <= b.y);
            }
            for node in [
                self.tree.resolve_widget(&m.band.controls.apply).unwrap(),
                self.tree.resolve_widget(&m.band.controls.close).unwrap(),
                self.tree.resolve_widget(&m.band.controls.details).unwrap(),
                self.tree.resolve_widget(&m.band.controls.inspection).unwrap(),
                self.tree.resolve_widget(&m.band.controls.split_apply).unwrap(),
                self.tree.resolve_widget(&m.band.controls.related).unwrap(),
            ] {
                let control = rect(node);
                assert!(control.y >= slot.y && control.bottom() <= slot.bottom(), "ordinary control fits stable deck vertically: {control:?} in {slot:?}");
                assert!(control.height <= self.app.context.theme.geometry.button.height, "the common application row metric covers the actual control");
            }
            let application = rect(self.tree.resolve_widget(&m.application).unwrap());
            assert_eq!(application.width, 120.0);
        }
        fn raw(&mut self, raw: RawInputEvent) {
            let mut inputs = Vec::new();
            self.fusion.process_raw_with_gesture_sessions(
                raw,
                InteractionDomainId::PRIMARY,
                &mut self.domains.primary_state_mut().gesture_registry,
                &self.tree,
                None,
                &mut inputs,
            );
            self.fusion.flush_with_gesture_sessions(&mut inputs);
            for input in inputs {
                if app::dispatch_session_input_to_app_root(
                    &mut self.app,
                    &mut self.tree,
                    &mut self.router,
                    self.domains.primary_state_mut(),
                    &input,
                    &mut self.text,
                ) {
                    continue;
                }
                let root = self.app.active_input_root_node();
                if app::dispatch_engine_action(
                    input.event(),
                    &mut self.app.context.registry.binding_registry,
                    &mut self.router,
                    &mut self.tree,
                    root,
                    self.domains.primary_state_mut(),
                    &mut self.text,
                    None,
                ) {
                    continue;
                }
                self.router.route_session_input_event(
                    &mut self.tree,
                    input,
                    Some(root),
                    &mut self.text,
                    None,
                    self.domains.primary_state_mut(),
                    &mut self.app.context.registry.binding_registry,
                );
            }
        }
        fn click(&mut self, point: Point) {
            for state in [RawButtonState::Pressed, RawButtonState::Released] {
                self.raw(RawInputEvent::PointerButton {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                    state,
                    position: point,
                });
            }
        }
        fn center<W: Widget>(&self, handle: &WidgetHandle<W>) -> Point {
            let node = self.tree.resolve_widget(handle).unwrap();
            let g = self.tree.own_presentation_geometry(node, self.scale).unwrap();
            let rect = g.rect.translate(-g.cumulative_scroll.0, -g.cumulative_scroll.1);
            rect.center()
        }
        fn click_handle<W: Widget>(&mut self, handle: &WidgetHandle<W>) {
            self.click(self.center(handle));
        }
        fn tab_point(&self, handle: &WidgetHandle<TabBar>, id: TabId) -> Point {
            let node = self.tree.resolve_widget(handle).unwrap();
            let g = self.tree.own_presentation_geometry(node, self.scale).unwrap();
            let (cell, scroll) = self.tree.read_widget(handle, |bar| (bar.primary_rect(id).unwrap(), bar.scroll_x())).unwrap();
            cell.translate(g.rect.x - g.cumulative_scroll.0 - scroll, g.rect.y - g.cumulative_scroll.1)
                .center()
        }
        fn field(&self, body: bool) -> WidgetHandle<TextField> {
            fn find(s: &Scenario, node: NodeId, base: NodeId, body: bool) -> Option<WidgetHandle<TextField>> {
                if s.tree.node(node).unwrap().widget.as_any().is::<TextField>() && (s.tree.is_descendant_or_same(node, base) != body) {
                    return s.tree.widget_handle(node).ok();
                }
                s.tree.children(node).into_iter().find_map(|child| find(s, child, base, body))
            }
            let root = if body {
                self.root
            } else {
                self.tree.resolve_widget(&self.screen.borrow().mounted.as_ref().unwrap().editor).unwrap()
            };
            find(self, root, self.app.base_screen_node.unwrap(), body).expect("actual mounted TextField")
        }
        fn assert_compact_details(&self, anchor: &WidgetHandle<Button>) -> WidgetHandle<TextField> {
            let field = self.field(true);
            let column = self.tree.parent(self.tree.resolve_widget(&field).unwrap()).unwrap();
            let panel = self.tree.parent(column).unwrap();
            let surface = self
                .tree
                .node(panel)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<crate::widgets::panel::Panel>()
                .expect("ordinary Panel recipe");
            assert!(surface.background.is_none(), "the body resolves its surface from the current theme");
            assert_eq!(surface.surface_border(&self.app.context.theme), self.app.context.theme.colors.borders.default);
            assert_eq!(surface.child, column);
            let rect = self.tree.get_absolute_paint_rect(panel).unwrap();
            let node = self.tree.resolve_widget(anchor).unwrap();
            let geometry = self.tree.own_presentation_geometry(node, 1.0).unwrap();
            let anchor = geometry.rect.translate(-geometry.cumulative_scroll.0, -geometry.cumulative_scroll.1);
            let expected = crate::core::popup::compute_popup_rect(anchor, rect.width, rect.height, self.allocation.width, self.allocation.height).0;
            assert_eq!(rect, expected, "compact body remains at its actual live anchor");
            assert_eq!(rect.width, 320.0_f32.min(self.allocation.width));
            assert!(rect.height > 34.0 && rect.height < self.allocation.height / 3.0);
            assert!(rect.x >= 0.0 && rect.right() <= self.allocation.width && rect.y >= 0.0 && rect.bottom() <= self.allocation.height);
            assert_eq!(self.screen.borrow().group_details.as_ref().unwrap().handle.status(), PopoverStatus::Open);
            field
        }
        fn type_text(&mut self, field: &WidgetHandle<TextField>, text: &str) -> String {
            let before = self.tree.read_widget(field, |f| f.text().to_owned()).unwrap();
            assert!(!text.is_empty(), "the delivery witness needs a concrete marker");
            self.click_handle(field);
            if self.domains.primary_state().keyboard_mode == crate::core::event::KeyboardAuthorityMode::Navigation {
                self.key(KeyCode::Enter, crate::core::event::PhysicalKeyCode::Enter);
            }
            self.raw(RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                text:      text.into(),
                modifiers: Modifiers::default(),
            });
            let after = self.tree.read_widget(field, |f| f.text().to_owned()).unwrap();
            assert_ne!(after, before, "ordinary TextInput must change the actual field");
            assert!(after.contains(text), "ordinary TextInput marker {text:?} missing from actual {after:?}");
            after
        }
        fn key(&mut self, key_code: KeyCode, physical_key: crate::core::event::PhysicalKeyCode) {
            for state in [crate::core::event::KeyState::Down, crate::core::event::KeyState::Up] {
                self.raw(RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    key_code,
                    physical_key,
                    state,
                    modifiers: Modifiers::default(),
                    repeat: false,
                    reservation: None,
                });
            }
        }
        fn button_token(&self, handle: &WidgetHandle<Button>) -> ActionActivationToken {
            let node = self.tree.resolve_widget(handle).unwrap();
            let owner = self.tree.node(node).unwrap().id;
            self.app
                .context
                .semantic_actions
                .discrete_presentations
                .iter()
                .find(|e| e.mount.owner() == owner)
                .unwrap()
                .live
                .presentation
                .as_ref()
                .unwrap()
                .activation
        }
        fn button_availability(&self, handle: &WidgetHandle<Button>) -> ActionAvailability {
            let owner = self.tree.node(self.tree.resolve_widget(handle).unwrap()).unwrap().id;
            self.app
                .context
                .semantic_actions
                .discrete_presentations
                .iter()
                .find(|e| e.mount.owner() == owner)
                .unwrap()
                .live
                .presentation
                .as_ref()
                .unwrap()
                .facts
                .availability
                .clone()
        }
        fn assert_related_open(&self, handle: &WidgetHandle<DropdownMenu>) -> u64 {
            assert!(self.tree.read_widget(handle, DropdownMenu::action_menu_open).unwrap(), "the real ordinary menu occurrence must open");
            let owner = self.tree.node(self.tree.resolve_widget(handle).unwrap()).unwrap().id;
            let entry = self.app.context.semantic_actions.dropdowns.iter().find(|e| e.mount.owner() == owner).unwrap();
            let session = entry.session.expect("actual opened menu session");
            assert_eq!(session, self.tree.read_widget(handle, DropdownMenu::action_session).unwrap());
            assert_eq!(entry.rows.len(), 1);
            assert_eq!(entry.rows[0].0, 1);
            assert_eq!(
                entry.rows[0].1.presentation.as_ref().unwrap().facts.availability,
                ActionAvailability::Enabled,
                "Close is available independently of disabled Apply"
            );
            session
        }
        fn named_button(&self, name: &str) -> WidgetHandle<Button> {
            fn find(s: &Scenario, node: NodeId, name: &str) -> Option<WidgetHandle<Button>> {
                if s.tree
                    .node(node)
                    .unwrap()
                    .widget
                    .as_any()
                    .downcast_ref::<Button>()
                    .is_some_and(|b| b.text.as_deref() == Some(name))
                {
                    return s.tree.widget_handle(node).ok();
                }
                s.tree.children(node).into_iter().find_map(|child| find(s, child, name))
            }
            find(self, self.root, name).expect("unique authored ordinary Button")
        }
    }
    use crate::runtime::actions::{ActionActivationToken, ActionAvailability};

    impl Scenario {
        fn document_bar(&self) -> WidgetHandle<TabBar> {
            let ids: Vec<_> = self.screen.borrow().records.iter().map(|record| TabId(record.id.0)).collect();
            self.tree
                .iter_nodes()
                .find_map(|(node, widget)| {
                    widget
                        .widget
                        .as_any()
                        .downcast_ref::<TabBar>()
                        .filter(|bar| bar.is_composed() && bar.axis() == Axis::Horizontal && bar.entries().iter().map(|entry| entry.id).eq(ids.iter().copied()))
                        .map(|_| self.tree.widget_handle(node).unwrap())
                })
                .expect("actual application document strip")
        }
        fn mouse_button_at(&mut self, clock: &mut Instant, position: Point, state: RawButtonState) {
            *clock += std::time::Duration::from_secs(1);
            self.raw(RawInputEvent::PointerButton {
                window_id: WindowId::PRIMARY,
                time: *clock,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state,
                position,
            });
        }
        fn mouse_move_at(&mut self, clock: &mut Instant, from: Point, position: Point) {
            *clock += std::time::Duration::from_millis(16);
            self.raw(RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time: *clock,
                device: PointerDevice::Mouse,
                position,
                delta: (position.x - from.x, position.y - from.y),
            });
        }
        fn begin_document_drag(&mut self, clock: &mut Instant, source: TabId, target: Point) {
            let bar = self.document_bar();
            let origin = self.tab_point(&bar, source);
            self.mouse_button_at(clock, origin, RawButtonState::Pressed);
            let owner = self.tree.widget_id_for_node(self.tree.resolve_widget(&bar).unwrap()).unwrap();
            assert_eq!(
                self.domains
                    .primary_state()
                    .pointer_capture_manager
                    .current_capture(crate::core::event::PointerId::MOUSE),
                Some(owner)
            );
            self.mouse_move_at(clock, origin, target);
            self.mouse_move_at(clock, target, Point::new(target.x + 0.5, target.y));
            assert!(self.screen.borrow().reorder_sink.take().is_none(), "motion never emits a semantic order");
        }
        fn mouse_click_at(&mut self, clock: &mut Instant, point: Point) {
            self.mouse_button_at(clock, point, RawButtonState::Pressed);
            self.mouse_button_at(clock, point, RawButtonState::Released);
        }
        fn key_at(&mut self, clock: &mut Instant, key_code: KeyCode, physical_key: crate::core::event::PhysicalKeyCode) {
            for state in [crate::core::event::KeyState::Down, crate::core::event::KeyState::Up] {
                *clock += std::time::Duration::from_millis(1);
                self.raw(RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time: *clock,
                    key_code,
                    physical_key,
                    state,
                    modifiers: Modifiers::default(),
                    repeat: false,
                    reservation: None,
                });
            }
        }
        fn text_at(&mut self, clock: &mut Instant, field: &WidgetHandle<TextField>, marker: &str) -> String {
            let point = self.center(field);
            self.mouse_click_at(clock, point);
            if self.domains.primary_state().keyboard_mode == crate::core::event::KeyboardAuthorityMode::Navigation {
                self.key_at(clock, KeyCode::Enter, crate::core::event::PhysicalKeyCode::Enter);
            }
            *clock += std::time::Duration::from_millis(1);
            self.raw(RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time:      *clock,
                text:      marker.into(),
                modifiers: Modifiers::default(),
            });
            let text = self.tree.read_widget(field, |field| field.text().to_owned()).unwrap();
            assert!(text.contains(marker));
            text
        }
    }

    type DocumentTabLeaf = (crate::core::scene::SceneNode, (f32, f32), Vec<crate::core::paint::ControlSubtreeMember>);

    fn document_tabs_leaves(nodes: &[crate::core::scene::SceneNode]) -> Vec<DocumentTabLeaf> {
        use crate::core::scene::SceneNode;
        fn walk(nodes: &[SceneNode], pose: (f32, f32), members: &mut Vec<crate::core::paint::ControlSubtreeMember>, out: &mut Vec<DocumentTabLeaf>) {
            for node in nodes {
                match node {
                    SceneNode::RetainedFragment(fragment) => {
                        if let Some(member) = fragment.control_subtree_member {
                            members.push(member);
                        }
                        walk(&fragment.children, (pose.0 + fragment.paint_translation.0, pose.1 + fragment.paint_translation.1), members, out);
                        if fragment.control_subtree_member.is_some() {
                            members.pop();
                        }
                    }
                    SceneNode::Clip(n) => walk(&n.children, pose, members, out),
                    SceneNode::Scroll(n) => walk(&n.children, pose, members, out),
                    SceneNode::Layer(n) => walk(&n.children, pose, members, out),
                    _ => out.push((node.clone(), pose, members.clone())),
                }
            }
        }
        let mut out = Vec::new();
        walk(nodes, (0.0, 0.0), &mut Vec::new(), &mut out);
        out
    }

    fn document_tabs_caption(s: &Scenario, caption: &str) -> (crate::core::scene::TextNode, (f32, f32)) {
        let leaves = document_tabs_leaves(&s.rendered_scene.as_ref().unwrap().root);
        let found: Vec<_> = leaves
            .into_iter()
            .filter_map(|(node, pose, _)| match node {
                crate::core::scene::SceneNode::Text(t) if t.text == caption => Some((t, pose)),
                _ => None,
            })
            .collect();
        assert_eq!(found.len(), 1, "current caption occurs once, with no stationary source copy: {caption}");
        found.into_iter().next().unwrap()
    }

    fn document_tabs_assert_passive_closes(s: &mut Scenario, closes: &[WidgetHandle<Button>]) {
        use crate::core::hit_test::HIT_TEST_ACCEL_THRESHOLD;
        let owners: Vec<_> = closes
            .iter()
            .map(|h| s.tree.widget_id_for_node(s.tree.resolve_widget(h).unwrap()).unwrap())
            .collect();
        assert!(s.tree.node_count() >= HIT_TEST_ACCEL_THRESHOLD, "actual retained workspace exercises the grid threshold");
        s.tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, s.allocation.width, s.allocation.height));
        assert!(s.tree.has_current_hit_test_grid(), "the actual allocated host has a current accelerated grid");
        for close in closes {
            let node = s.tree.resolve_widget(close).unwrap();
            assert!(s.tree.document_tab_passive_node(node));
            let pose = s.tree.document_tab_close_pose(node).unwrap().0;
            let canonical = s.center(close);
            for point in [canonical, Point::new(canonical.x + pose.0, canonical.y + pose.1)] {
                for hit in [
                    s.tree.hit_test_for_routing_in_root(point.x, point.y, Some(s.root)).map(|(hit, _)| hit),
                    s.tree.hit_test_in_subtree(point.x, point.y, s.root),
                ] {
                    assert!(!hit.is_some_and(|hit| owners.contains(&hit.widget_id)), "neither the old nor moved suffix acquires a pointer target");
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn document_tabs_live_actual_fresh_traversal_matches_retained() {
        use crate::{
            compositor::{Compositor, SceneKey, SurfaceId},
            core::{
                composition::{document_tabs, mount},
                event::CancellationReason,
                rect_authority::PaintAuthorityGuard,
                scene::{SceneGraph, SceneNode},
            },
            model::tab_bar::{tab_bar_sink, tab_reorder_sink},
            renderer::{DrawPlanBuilder, mesh_cache::MeshCache, wgpu_renderer::WgpuRenderer},
            runtime::binding_registry::BindingRegistry,
            widgets::{TabBar, TabEntries, TabEntry, TabId, button::Button, flex::Flex, scroll_area::ScrollArea},
        };
        use std::{
            collections::HashMap,
            io::Write,
            sync::{
                Arc,
                atomic::{AtomicBool, Ordering},
            },
        };
        fn read_compiled_surface(renderer: &WgpuRenderer, compiled: &crate::renderer::MultiTargetDrawPlan, surface_id: SurfaceId) -> Option<Vec<u8>> {
            let gpu = renderer.gpu_resources();
            let descriptor = compiled.get_target(surface_id).expect("compiled target descriptor");
            let (width, height) = descriptor.physical_size;
            let output = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label:                          Some("SPEC-HAL-359 output"),
                size:                           wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count:                1,
                sample_count:                   1,
                dimension:                      wgpu::TextureDimension::D2,
                format:                         gpu.format,
                usage:                          wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats:                   &[],
                texture_binding_view_dimension: None,
            });
            let render = renderer.encode_compiled_target_for_test(compiled, surface_id, &output.create_view(&wgpu::TextureViewDescriptor::default()))?;

            let unpadded_bytes_per_row = width * 4;
            let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label:              Some("SPEC-HAL-359 readback"),
                size:               u64::from(padded_bytes_per_row * height),
                usage:              wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut copy = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("SPEC-HAL-359 copy"),
            });
            copy.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture:   &output,
                    mip_level: 0,
                    origin:    wgpu::Origin3d::ZERO,
                    aspect:    wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset:         0,
                        bytes_per_row:  Some(padded_bytes_per_row),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            renderer.submit_compiled_target_for_test(render);
            gpu.queue.submit([copy.finish()]);

            let done = Arc::new(AtomicBool::new(false));
            let succeeded = Arc::new(AtomicBool::new(false));
            let done_for_callback = done.clone();
            let succeeded_for_callback = succeeded.clone();
            let slice = readback.slice(..);
            slice.map_async(wgpu::MapMode::Read, move |result| {
                succeeded_for_callback.store(result.is_ok(), Ordering::Release);
                done_for_callback.store(true, Ordering::Release);
            });
            while !done.load(Ordering::Acquire) {
                let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            }
            assert!(succeeded.load(Ordering::Acquire), "SPEC-HAL-359 readback failed");

            let mapped = slice.get_mapped_range().expect("mapped readback range");
            let mut rgba = Vec::with_capacity((width * height * 4) as usize);
            for row in 0..height as usize {
                let start = row * padded_bytes_per_row as usize;
                let end = start + unpadded_bytes_per_row as usize;
                for pixel in mapped[start..end].chunks_exact(4) {
                    match gpu.format {
                        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                            rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
                        }
                        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {
                            rgba.extend_from_slice(pixel);
                        }
                        format => panic!("unsupported SPEC-HAL-359 target format {format:?}"),
                    }
                }
            }
            drop(mapped);
            readback.unmap();
            Some(rgba)
        }
        fn omit_close(nodes: &[SceneNode], scope: crate::utils::id::TreeWidgetId, index: usize) -> Vec<SceneNode> {
            nodes
                .iter()
                .filter_map(|node| {
                    let mut node = node.clone();
                    match &mut node {
                        SceneNode::RetainedFragment(f) => {
                            if f.control_subtree_member
                                .is_some_and(|m| m.scope == scope && m.z_index == 16 && m.member_index == index)
                            {
                                return None;
                            }
                            f.children = Arc::from(omit_close(&f.children, scope, index));
                        }
                        SceneNode::Clip(n) => n.children = omit_close(&n.children, scope, index),
                        SceneNode::Scroll(n) => n.children = omit_close(&n.children, scope, index),
                        SceneNode::Layer(n) => n.children = omit_close(&n.children, scope, index),
                        _ => {}
                    }
                    Some(node)
                })
                .collect()
        }
        fn changed_pixels(a: &[u8], b: &[u8], rect: RectF, width: u32, height: u32, scale: f32) -> usize {
            let mut changed = 0;
            for y in ((rect.y.max(0.0) * scale).ceil() as u32)..((rect.bottom() * scale).floor().max(0.0) as u32).min(height) {
                for x in ((rect.x.max(0.0) * scale).ceil() as u32)..((rect.right() * scale).floor().max(0.0) as u32).min(width) {
                    let at = ((y * width + x) * 4) as usize;
                    changed += usize::from(a[at..at + 4] != b[at..at + 4]);
                }
            }
            changed
        }
        fn deliver(
            tree: &mut WidgetTree,
            root: NodeId,
            domains: &mut InteractionDomains,
            fusion: &mut InputFusion,
            router: &mut EventRouter,
            text: &mut FontManagerTextEngine,
            bindings: &mut BindingRegistry,
            raw: RawInputEvent,
        ) {
            let mut events = Vec::new();
            fusion.process_raw_with_gesture_sessions(
                raw,
                InteractionDomainId::PRIMARY,
                &mut domains.primary_state_mut().gesture_registry,
                tree,
                None,
                &mut events,
            );
            fusion.flush_with_gesture_sessions(&mut events);
            for event in events {
                router.route_session_input_event(tree, event, Some(root), text, None, domains.primary_state_mut(), bindings);
            }
        }
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut bar = TabBar::new(tab_bar_sink()).with_reorder_sink(tab_reorder_sink());
        bar.set_entries(TabEntries::try_new((1..=8).map(|id| TabEntry::new(TabId(id), format!("Record {id}"))).collect()).unwrap());
        let strip =
            mount(&mut tree, root, document_tabs(bar, (1..=8).map(|id| (TabId(id), Button::with_text(format!("Close {id}")))).collect()).unwrap()).unwrap();
        strip.set_active_tab(&mut tree, Some(TabId(1))).unwrap();
        let viewport = tree.children(root)[0];
        let bar_node = tree.children(viewport)[0];
        let bar = tree.widget_handle::<TabBar>(bar_node).unwrap();
        let close = strip.close_handle(TabId(2)).unwrap();
        let close_node = tree.resolve_widget(&close).unwrap();
        let close_owner = tree.widget_id_for_node(close_node).unwrap();
        let close_mount = tree.concrete_mount(close_owner).unwrap();
        let area = tree.widget_handle::<ScrollArea>(viewport).unwrap();
        let mut frames = RetainedSceneTestHarness::new_at_scale(1.25);
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut fusion = InputFusion::new();
        let mut bindings = BindingRegistry::new();
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let theme = Theme::light();
        let icons = crate::core::icons::builtin_registry();
        let constraints = Constraints::tight(Size::new(320.0, 100.0));
        let scale = 1.25;
        frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        tree.update_widget(&area, |area, effects| {
            area.scroll_to(40.0, 0.0);
            effects.invalidate_layout();
        })
        .unwrap();
        frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        assert_eq!(tree.cumulative_scroll_offset(bar_node).0, 40.0);
        let origin = tree.get_absolute_paint_rect(bar_node).unwrap();
        let primary = |tree: &WidgetTree, id| {
            tree.read_widget(&bar, |bar| bar.primary_rect(id).unwrap())
                .unwrap()
                .translate(origin.x - 40.0, origin.y)
        };
        let first = primary(&tree, TabId(1));
        let second = primary(&tree, TabId(2));
        let from = Point::new(second.x + 10.25, second.center().y);
        let to = Point::new(first.x + first.width * 0.75, first.center().y);
        assert!(to.x > 0.0);
        let mut now = Instant::now();
        for raw in [
            RawInputEvent::PointerButton {
                window_id: WindowId::PRIMARY,
                time:      now,
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
                state:     RawButtonState::Pressed,
                position:  from,
            },
            RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time:      now,
                device:    PointerDevice::Mouse,
                position:  to,
                delta:     (to.x - from.x, 0.0),
            },
            RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time:      now,
                device:    PointerDevice::Mouse,
                position:  Point::new(to.x + 0.25, to.y),
                delta:     (0.25, 0.0),
            },
        ] {
            deliver(&mut tree, root, &mut domains, &mut fusion, &mut router, &mut text, &mut bindings, raw);
        }
        assert_eq!(
            domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(crate::core::event::PointerId::MOUSE),
            tree.widget_id_for_node(bar_node)
        );
        let viewport_rect = RectF::new(0.0, 0.0, 320.0, 100.0);
        let mut compositor = Compositor::new(viewport_rect);
        let surface = compositor.create_surface(0, viewport_rect, SceneKey::BASE);
        let (pw, ph) = (400u32, 125u32);
        let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).expect("actual ordinary Metal adapter");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        renderer.register_headless_render_target(surface, (pw, ph), scale).unwrap();
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let output = std::env::temp_dir().join(format!("halcyon-document-tabs-actual-fresh-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&output).unwrap();
        println!("document_tabs_actual_fresh evidence_dir={}", output.display());
        let mut render = |scene: SceneGraph, name: &str| {
            let plan = DrawPlanBuilder::new()
                .build_multi(&HashMap::from([(surface, scene)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                .unwrap();
            let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("actual R01 ordinary frame");
            let rgba = read_compiled_surface(&renderer, &compiled, surface).unwrap();
            let file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(output.join(format!("{name}.ppm")))
                .unwrap();
            let mut file = std::io::BufWriter::new(file);
            write!(file, "P6\n{pw} {ph}\n255\n").unwrap();
            for pixel in rgba.chunks_exact(4) {
                file.write_all(&pixel[..3]).unwrap();
            }
            file.flush().unwrap();
            rgba
        };
        let mut previous_pixels = None;
        let mut previous_close_color = None;
        let bar_owner = tree.widget_id_for_node(bar_node).unwrap();
        for changed in [false, true] {
            if changed {
                tree.update_widget(&bar, |bar, effects| {
                    let mut entries = bar.entries().to_vec();
                    let source = entries.iter_mut().find(|e| e.id == TabId(2)).unwrap();
                    source.label = "Current Record 2 λ".into();
                    source.icon = Some(crate::core::icon::IconId::FOLDER);
                    source.display = crate::widgets::TabDisplay::TextAndIcon;
                    source.dirty = true;
                    source.description = Some("Current unsaved document".into());
                    bar.set_entries(TabEntries::try_new(entries).unwrap());
                    effects.invalidate_layout();
                })
                .unwrap();
                tree.request_widget_enabled_handle(&close, false).unwrap();
                crate::core::widget_availability::apply_pending_widget_availability_in_root(
                    &mut tree,
                    &mut router,
                    &mut fusion,
                    domains.primary_state_mut(),
                    &mut text,
                    root,
                    true,
                );
            }
            let retained = frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            assert!(retained.scene_built);
            assert!(!tree.has_control_subtree_main_affordances());
            assert!(!app::subtree_has_window_popup(&tree, root));
            assert!(!tree.has_modal_composition_for(root));
            let (pose, lift) = tree.document_tab_close_pose(close_node).unwrap();
            assert!(pose.0 != 0.0 && lift.is_some());
            assert_eq!(tree.concrete_mount(close_owner), Some(close_mount.clone()));
            assert!(tree.children(bar_node).into_iter().all(|node| tree.document_tab_passive_node(node)));
            assert!(
                tree.children(bar_node)
                    .into_iter()
                    .any(|node| tree.document_tab_close_pose(node).unwrap().0 == (0.0, 0.0))
            );
            tree.recompute_dirty_flags();
            tree.mark_subtree_paint_dirty(root);
            let mut triggers = Vec::new();
            let _paint = PaintAuthorityGuard::enter();
            let epochs: Vec<_> = tree
                .iter_nodes()
                .map(|(id, node)| (id, node.layout_epoch, tree.get_absolute_paint_rect(id)))
                .collect();
            let (fresh, hits) = app::paint_tree_with_appearance(
                &tree,
                root,
                &theme,
                &mut text,
                &icons,
                frames.frame_time_ms,
                frames.transition_layer.timeline(),
                &Default::default(),
                scale,
                None,
                &mut triggers,
                None,
                &domains,
                WindowId::PRIMARY,
            )
            .expect("real current registered window/root publication");
            drop(_paint);
            assert_eq!(
                epochs,
                tree.iter_nodes()
                    .map(|(id, node)| (id, node.layout_epoch, tree.get_absolute_paint_rect(id)))
                    .collect::<Vec<_>>(),
                "direct paint performs no Layout/geometry mutation"
            );
            let owners: Vec<_> = tree.children(bar_node).into_iter().map(|node| tree.widget_id_for_node(node).unwrap()).collect();
            assert!(hits.iter().all(|hit| !owners.contains(&hit.widget_id)));
            assert!(triggers.is_empty(), "this actual fresh fixture emits no tooltip; not a positive suppression discriminator");
            for node in tree.children(bar_node) {
                let rect = tree.get_absolute_paint_rect(node).unwrap();
                let scroll = tree.cumulative_scroll_offset(node);
                let offset = tree.document_tab_close_pose(node).unwrap().0;
                for point in [
                    rect.translate(-scroll.0, -scroll.1).center(),
                    rect.translate(offset.0 - scroll.0, offset.1 - scroll.1).center(),
                ] {
                    assert!(
                        !tree
                            .hit_test_in_subtree(point.x, point.y, root)
                            .is_some_and(|hit| owners.contains(&hit.widget_id))
                    );
                }
            }
            let a = document_tabs_leaves(&retained.scene_root);
            let b = document_tabs_leaves(&fresh.root);
            for leaves in [&a, &b] {
                let closes: Vec<_> = leaves
                    .iter()
                    .filter(|(node, _, _)| matches!(node, crate::core::scene::SceneNode::Text(t) if t.text=="Close 2"))
                    .collect();
                assert_eq!(closes.len(), 1, "actual current Close paints exactly once");
                assert_eq!(closes[0].1, pose);
                assert_eq!(closes[0].2.iter().map(|m| m.z_index).collect::<Vec<_>>(), [32, 16]);
                assert_eq!(closes[0].2[1].scope, bar_owner);
                assert_eq!(closes[0].2[1].member_index, 1, "original role index survives the private lift");
                let caption = if changed { "Current Record 2 λ" } else { "Record 2" };
                assert_eq!(
                    leaves
                        .iter()
                        .filter(|(node, _, _)| matches!(node,SceneNode::Text(t) if t.text==caption && t.z_index==30))
                        .count(),
                    1
                );
                if changed {
                    assert!(!leaves.iter().any(|(node, _, _)| matches!(node,SceneNode::Text(t) if t.text=="Record 2")));
                    assert!(leaves.iter().any(|(node, _, _)| matches!(node, SceneNode::Path(_))), "current folder icon is actual path content");
                    assert!(leaves.iter().any(|(node, _, _)| matches!(node,SceneNode::RoundedRect(n) if n.z_index==30)), "current dirty mark is present");
                }
            }
            assert!(format!("{a:?}") == format!("{b:?}"), "actual fresh and retained current commands, including keys/poses/order");
            let close_color = b
                .iter()
                .find_map(|(n, _, _)| match n {
                    SceneNode::Text(t) if t.text == "Close 2" => Some(t.color),
                    _ => None,
                })
                .unwrap();
            if changed {
                assert_ne!(previous_close_color, Some(close_color));
                assert!(!tree.read_widget(&close, Button::is_enabled).unwrap());
            }
            previous_close_color = Some(close_color);
            let stage = if changed { "current-content" } else { "dragged" };
            let mut retained_scene = SceneGraph::new();
            retained_scene.clear_color = theme.colors.surfaces.base0.into();
            retained_scene.root = retained.scene_root;
            assert_eq!(fresh.clear_color, retained_scene.clear_color);
            let retained_pixels = render(retained_scene, &format!("{stage}-retained"));
            let fresh_pixels = render(fresh.clone(), &format!("{stage}-actual-fresh"));
            assert!(retained_pixels == fresh_pixels, "actual CurrentSceneSink/paint_node and retained Metal pixels agree");
            if changed {
                assert!(previous_pixels.as_ref().is_some_and(|old| *old != fresh_pixels), "stationary current metadata/availability changes actual pixels");
            }
            previous_pixels = Some(fresh_pixels.clone());
            let mut without_source = fresh.clone();
            without_source.root = omit_close(&without_source.root, bar_owner, 1);
            let without_source = render(without_source, &format!("{stage}-without-source-close"));
            let scroll = tree.cumulative_scroll_offset(close_node);
            let moved = tree
                .get_absolute_paint_rect(close_node)
                .unwrap()
                .translate(pose.0 - scroll.0, pose.1 - scroll.1);
            let source_pixels = changed_pixels(&fresh_pixels, &without_source, moved, pw, ph, scale);
            assert!(source_pixels >= 4, "the current translated source Close is visibly above the source face");
            let face = b
                .iter()
                .find_map(|(node, _, _)| match node {
                    SceneNode::Rect(n) if n.z_index == 24 => Some(n.rect.translate(-scroll.0, -scroll.1)),
                    _ => None,
                })
                .unwrap();
            let neighbor = tree.resolve_widget(&strip.close_handle(TabId(1)).unwrap()).unwrap();
            let neighbor_pose = tree.document_tab_close_pose(neighbor).unwrap().0;
            let neighbor_rect = tree
                .get_absolute_paint_rect(neighbor)
                .unwrap()
                .translate(neighbor_pose.0 - scroll.0, neighbor_pose.1 - scroll.1);
            let overlap = face
                .intersection(&neighbor_rect)
                .unwrap()
                .intersection(&tree.get_absolute_paint_rect(viewport).unwrap())
                .unwrap();
            assert!(overlap.width > 0.0 && overlap.height > 0.0);
            let mut without_neighbor = fresh.clone();
            without_neighbor.root = omit_close(&without_neighbor.root, bar_owner, 0);
            let without_neighbor = render(without_neighbor, &format!("{stage}-without-neighbor-close"));
            assert_eq!(
                changed_pixels(&fresh_pixels, &without_neighbor, overlap, pw, ph, scale),
                0,
                "lifted source face actually covers neighboring Close pixels"
            );
            println!(
                "document_tabs_actual_fresh stage={stage} scale={scale} scroll={scroll:?} pose={pose:?} source_close_pixels={source_pixels} overlap={overlap:?} prefix=32/16"
            );
        }
        router.cancel_pointer_session_with_tree(&mut tree, crate::core::event::PointerId::MOUSE, CancellationReason::SystemCancel, domains.primary_state_mut());
        now += std::time::Duration::from_millis(16);
        deliver(
            &mut tree,
            root,
            &mut domains,
            &mut fusion,
            &mut router,
            &mut text,
            &mut bindings,
            RawInputEvent::PointerButton {
                window_id: WindowId::PRIMARY,
                time:      now,
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
                state:     RawButtonState::Released,
                position:  to,
            },
        );
        assert!(tree.children(bar_node).into_iter().all(|node| !tree.document_tab_passive_node(node)));
        tree.request_widget_enabled_handle(&close, true).unwrap();
        crate::core::widget_availability::apply_pending_widget_availability_in_root(
            &mut tree,
            &mut router,
            &mut fusion,
            domains.primary_state_mut(),
            &mut text,
            root,
            true,
        );
        let restored = frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        assert!(restored.scene_built);
        let mut checked = 0;
        for node in tree.children(bar_node) {
            let rect = tree.get_absolute_paint_rect(node).unwrap();
            let scroll = tree.cumulative_scroll_offset(node);
            let point = rect.translate(-scroll.0, -scroll.1).center();
            if tree.get_absolute_paint_rect(viewport).unwrap().contains(point) {
                assert_eq!(tree.hit_test_in_subtree(point.x, point.y, root).unwrap().widget_id, tree.widget_id_for_node(node).unwrap());
                checked += 1;
            }
        }
        assert!(checked >= 1);
        let mut triggers = Vec::new();
        let missing = WindowId(907);
        assert!(domains.domain_for_window(missing).is_none());
        let mut retired_tree = WidgetTree::new();
        let retired_root = retired_tree.create_root(Box::new(Flex::column()), None, 0);
        retired_tree.remove_node(retired_root);
        assert!(retired_tree.node(retired_root).is_none());
        let epochs: Vec<_> = tree
            .iter_nodes()
            .map(|(id, node)| (id, node.layout_epoch, tree.get_absolute_paint_rect(id)))
            .collect();
        {
            let _paint = PaintAuthorityGuard::enter();
            assert!(
                app::paint_tree_with_appearance(
                    &tree,
                    root,
                    &theme,
                    &mut text,
                    &icons,
                    frames.frame_time_ms,
                    frames.transition_layer.timeline(),
                    &Default::default(),
                    scale,
                    None,
                    &mut triggers,
                    None,
                    &domains,
                    missing
                )
                .is_none()
            );
            assert!(triggers.is_empty());
            assert!(
                app::paint_tree_with_appearance(
                    &retired_tree,
                    retired_root,
                    &theme,
                    &mut text,
                    &icons,
                    frames.frame_time_ms,
                    frames.transition_layer.timeline(),
                    &Default::default(),
                    scale,
                    None,
                    &mut triggers,
                    None,
                    &domains,
                    WindowId::PRIMARY
                )
                .is_none()
            );
            assert!(triggers.is_empty());
        }
        assert_eq!(
            epochs,
            tree.iter_nodes()
                .map(|(id, node)| (id, node.layout_epoch, tree.get_absolute_paint_rect(id)))
                .collect::<Vec<_>>()
        );
        tree.recompute_dirty_flags();
        tree.mark_subtree_paint_dirty(root);
        assert!(!tree.has_control_subtree_main_affordances() && !app::subtree_has_window_popup(&tree, root) && !tree.has_modal_composition_for(root));
        let _paint = PaintAuthorityGuard::enter();
        let (fresh, hits) = app::paint_tree_with_appearance(
            &tree,
            root,
            &theme,
            &mut text,
            &icons,
            frames.frame_time_ms,
            frames.transition_layer.timeline(),
            &Default::default(),
            scale,
            None,
            &mut triggers,
            None,
            &domains,
            WindowId::PRIMARY,
        )
        .expect("valid fixture remains paintable after refused publications");
        drop(_paint);
        assert!(
            document_tabs_leaves(&fresh.root)
                .iter()
                .any(|(n, _, _)| matches!(n,SceneNode::Text(t) if t.text=="Close 1"))
        );
        assert!(hits.iter().all(|hit| tree.find_by_id(hit.widget_id).is_some()));
        let mut retained_scene = SceneGraph::new();
        retained_scene.clear_color = theme.colors.surfaces.base0.into();
        retained_scene.root = restored.scene_root;
        assert!(render(retained_scene, "restored-retained") == render(fresh, "restored-actual-fresh"));
        println!("document_tabs_actual_fresh refusal_missing_window=true refusal_retired_root=true tooltip_append=0 restored_visible_closes={checked}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn document_tabs_live_workspace_light_dark_current_content_actual_metal() {
        use crate::{
            compositor::{Compositor, SceneKey, SurfaceId},
            core::{
                event::{CancellationReason, PointerId},
                scene::{SceneGraph, SceneNode},
            },
            renderer::{DrawPlanBuilder, mesh_cache::MeshCache, wgpu_renderer::WgpuRenderer},
        };
        use std::{
            collections::HashMap,
            io::Write,
            sync::{
                Arc,
                atomic::{AtomicBool, Ordering},
            },
        };
        fn read_compiled_surface(renderer: &WgpuRenderer, compiled: &crate::renderer::MultiTargetDrawPlan, surface_id: SurfaceId) -> Option<Vec<u8>> {
            let gpu = renderer.gpu_resources();
            let descriptor = compiled.get_target(surface_id).expect("compiled target descriptor");
            let (width, height) = descriptor.physical_size;
            let output = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label:                          Some("SPEC-HAL-359 output"),
                size:                           wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count:                1,
                sample_count:                   1,
                dimension:                      wgpu::TextureDimension::D2,
                format:                         gpu.format,
                usage:                          wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats:                   &[],
                texture_binding_view_dimension: None,
            });
            let render = renderer.encode_compiled_target_for_test(compiled, surface_id, &output.create_view(&wgpu::TextureViewDescriptor::default()))?;

            let unpadded_bytes_per_row = width * 4;
            let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label:              Some("SPEC-HAL-359 readback"),
                size:               u64::from(padded_bytes_per_row * height),
                usage:              wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut copy = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("SPEC-HAL-359 copy"),
            });
            copy.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture:   &output,
                    mip_level: 0,
                    origin:    wgpu::Origin3d::ZERO,
                    aspect:    wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset:         0,
                        bytes_per_row:  Some(padded_bytes_per_row),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            renderer.submit_compiled_target_for_test(render);
            gpu.queue.submit([copy.finish()]);

            let done = Arc::new(AtomicBool::new(false));
            let succeeded = Arc::new(AtomicBool::new(false));
            let done_for_callback = done.clone();
            let succeeded_for_callback = succeeded.clone();
            let slice = readback.slice(..);
            slice.map_async(wgpu::MapMode::Read, move |result| {
                succeeded_for_callback.store(result.is_ok(), Ordering::Release);
                done_for_callback.store(true, Ordering::Release);
            });
            while !done.load(Ordering::Acquire) {
                let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            }
            assert!(succeeded.load(Ordering::Acquire), "SPEC-HAL-359 readback failed");

            let mapped = slice.get_mapped_range().expect("mapped readback range");
            let mut rgba = Vec::with_capacity((width * height * 4) as usize);
            for row in 0..height as usize {
                let start = row * padded_bytes_per_row as usize;
                let end = start + unpadded_bytes_per_row as usize;
                for pixel in mapped[start..end].chunks_exact(4) {
                    match gpu.format {
                        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                            rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
                        }
                        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {
                            rgba.extend_from_slice(pixel);
                        }
                        format => panic!("unsupported SPEC-HAL-359 target format {format:?}"),
                    }
                }
            }
            drop(mapped);
            readback.unmap();
            Some(rgba)
        }
        fn omit_lifted_close(nodes: &[SceneNode], scope: crate::utils::id::TreeWidgetId) -> Vec<SceneNode> {
            nodes
                .iter()
                .filter_map(|node| {
                    let mut node = node.clone();
                    match &mut node {
                        SceneNode::RetainedFragment(f) => {
                            if f.control_subtree_member.is_some_and(|m| m.scope == scope && m.z_index == 32) {
                                return None;
                            }
                            f.children = Arc::from(omit_lifted_close(&f.children, scope));
                        }
                        SceneNode::Clip(n) => n.children = omit_lifted_close(&n.children, scope),
                        SceneNode::Scroll(n) => n.children = omit_lifted_close(&n.children, scope),
                        SceneNode::Layer(n) => n.children = omit_lifted_close(&n.children, scope),
                        _ => {}
                    }
                    Some(node)
                })
                .collect()
        }
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let output = std::env::temp_dir().join(format!("halcyon-document-tabs-live-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&output).unwrap();
        println!("document_tabs_live evidence_dir={}", output.display());
        let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).expect("actual ordinary Metal adapter");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        for (dark, theme_name) in [(false, "light"), (true, "dark")] {
            for (logical_width, allocation_name) in [(1100u32, "normal"), (700u32, "constrained")] {
                for &scale in if logical_width == 700 { &[1.0f32, 2.0, 1.25][..] } else { &[1.0f32, 2.0][..] } {
                    let height = 850u32;
                    let (pw, ph) = ((logical_width as f32 * scale) as u32, (height as f32 * scale) as u32);
                    let viewport = RectF::new(0.0, 0.0, logical_width as f32, height as f32);
                    let mut compositor = Compositor::new(viewport);
                    let surface = compositor.create_surface(0, viewport, SceneKey::BASE);
                    renderer.register_headless_render_target(surface, (pw, ph), scale).unwrap();
                    let mut s = Scenario::new();
                    s.scale = scale;
                    s.allocation = Size::new(logical_width as f32, height as f32);
                    s.settle();
                    if dark {
                        let toggle = s.named_button("Light / Dark");
                        s.click_handle(&toggle);
                        s.settle();
                    }
                    let mut clock = Instant::now();
                    if scale == 1.25 {
                        let add = s.named_button("Add");
                        for _ in 0..8 {
                            let point = s.center(&add);
                            s.mouse_click_at(&mut clock, point);
                            s.settle();
                        }
                        let bar = s.document_bar();
                        let node = s.tree.resolve_widget(&bar).unwrap();
                        let area = s
                            .tree
                            .widget_handle::<crate::widgets::scroll_area::ScrollArea>(s.tree.parent(node).unwrap())
                            .unwrap();
                        s.tree
                            .update_widget(&area, |area, effects| {
                                area.scroll_to(40.0, 0.0);
                                effects.invalidate_layout();
                            })
                            .unwrap();
                        s.settle();
                        let point = s.tab_point(&bar, TabId(1));
                        s.mouse_click_at(&mut clock, point);
                        s.settle();
                        assert!(s.tree.cumulative_scroll_offset(node).0 > 0.0, "fractional-DPR frame must have real nonzero ScrollArea translation");
                        assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
                    }
                    let bar = s.document_bar();
                    let bar_node = s.tree.resolve_widget(&bar).unwrap();
                    let bar_owner = s.tree.widget_id_for_node(bar_node).unwrap();
                    let close = s.screen.borrow().mounted.as_ref().unwrap().documents.close_handle(TabId(2)).unwrap();
                    let close_node = s.tree.resolve_widget(&close).unwrap();
                    let close_owner = s.tree.widget_id_for_node(close_node).unwrap();
                    let close_mount = s.tree.concrete_mount(close_owner).unwrap();
                    let render = |s: &mut Scenario, renderer: &mut WgpuRenderer, name: &str| {
                        let scene = s.rendered_scene.as_ref().unwrap().clone();
                        let plan = DrawPlanBuilder::new()
                            .build_multi(&HashMap::from([(surface, scene.clone())]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                            .unwrap();
                        let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("actual live document-tab frame");
                        let rgba = read_compiled_surface(renderer, &compiled, surface).unwrap();
                        assert!(rgba.chunks_exact(4).all(|p| p[3] == 255));
                        let path = output.join(format!("{theme_name}-{allocation_name}-{scale}x-{name}.ppm"));
                        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
                        write!(file, "P6\n{pw} {ph}\n255\n").unwrap();
                        for pixel in rgba.chunks_exact(4) {
                            file.write_all(&pixel[..3]).unwrap();
                        }
                        if let Some((pose, lift)) = s.tree.document_tab_close_pose(close_node) {
                            assert!(lift.is_some());
                            let geometry = s.tree.get_absolute_paint_rect(close_node).unwrap();
                            let scroll = s.tree.cumulative_scroll_offset(close_node);
                            let moved = geometry.translate(pose.0 - scroll.0, pose.1 - scroll.1);
                            let mut reference = scene.clone();
                            reference.root = omit_lifted_close(&reference.root, bar_owner);
                            let plan = DrawPlanBuilder::new()
                                .build_multi(&HashMap::from([(surface, reference)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                                .unwrap();
                            let reference = renderer
                                .compile_multi(&plan)
                                .unwrap()
                                .expect_ready("same current source with only the lifted Close removed");
                            let without_close = read_compiled_surface(renderer, &reference, surface).unwrap();
                            let mut changed = 0;
                            for y in ((moved.y.max(0.0) * scale).ceil() as u32)..((moved.bottom().min(height as f32) * scale).floor() as u32) {
                                for x in ((moved.x.max(0.0) * scale).ceil() as u32)..((moved.right().min(logical_width as f32) * scale).floor() as u32) {
                                    let at = ((y * pw + x) * 4) as usize;
                                    changed += usize::from(rgba[at..at + 3] != without_close[at..at + 3]);
                                }
                            }
                            assert!(changed >= 4, "the same current Close must really render above the lifted face, not disappear below it: {name} {changed}");
                            println!(
                                "document_tabs_frame {theme_name}/{allocation_name}/{scale}/{name} close_pose={pose:?} close_rect={moved:?} close_pixels={changed} main_prefix=32/16"
                            );
                        }
                        rgba
                    };
                    s.settle();
                    assert_eq!(
                        s.frames.active_layout_transitions.active_count(),
                        0,
                        "baseline must have completed the genuine preceding theme/record layout transitions"
                    );
                    let baseline = render(&mut s, &mut renderer, "01-initial");
                    let before = s.screen.borrow().records.clone();
                    let geometry = s.workspace_geometry();
                    let bottom = s.tree.get_absolute_paint_rect(bar_node).unwrap().bottom() + 4.0;
                    let canonical_close = s.frames.local_fragment(close_owner).unwrap();
                    let first = s.tab_point(&bar, TabId(1));
                    s.begin_document_drag(&mut clock, TabId(2), Point::new(first.x + 0.25, first.y));
                    s.frame_now();
                    let now = s.elapsed;
                    let epoch = s.tree.node(bar_node).unwrap().layout_epoch;
                    render(&mut s, &mut renderer, "02-current-pointer");
                    assert!(s.frame_at(now + 0.11, 0.11));
                    let middle = render(&mut s, &mut renderer, "03-sliding-neighbor");
                    assert!(s.frame_at(now + 0.25, 0.14));
                    let settled = render(&mut s, &mut renderer, "04-settled-pointer");
                    assert!(middle != settled, "actual intermediate neighbor pixels differ from its settled position");
                    assert!(!s.last_needs_next_frame);
                    assert!(Arc::ptr_eq(&canonical_close, &s.frames.local_fragment(close_owner).unwrap()));
                    assert_eq!(s.tree.node(bar_node).unwrap().layout_epoch, epoch);
                    // Full-workspace lower content remains unchanged throughout preview.
                    let start = ((bottom * scale).ceil() as usize) * pw as usize * 4;
                    assert!(&baseline[start..] == &middle[start..], "the genuine settled pane is pixel-identical during neighbor interpolation");
                    assert!(&baseline[start..] == &settled[start..], "the genuine settled pane is pixel-identical after neighbor interpolation");
                    s.assert_workspace_geometry(&geometry);
                    // Refresh genuine current metadata and the same Button while the pointer is stationary.
                    s.tree
                        .update_widget(&bar, |bar, effects| {
                            let mut entries = bar.entries().to_vec();
                            let e = entries.iter_mut().find(|e| e.id == TabId(2)).unwrap();
                            e.label = "Live Record 2 λ".into();
                            assert_ne!(e.icon, Some(halcyon::core::icon::IconId::FOLDER));
                            e.icon = Some(halcyon::core::icon::IconId::FOLDER);
                            e.display = TabDisplay::TextAndIcon;
                            e.dirty = !e.dirty;
                            e.description = e.dirty.then(|| "Current unsaved document".into());
                            bar.set_entries(TabEntries::try_new(entries).unwrap());
                            effects.invalidate_layout();
                        })
                        .unwrap();
                    s.tree.request_widget_enabled_handle(&close, false).unwrap();
                    s.frame_now();
                    let changed = render(&mut s, &mut renderer, "05-stationary-current-content");
                    assert!(changed != settled, "stationary content update changes actual pixels");
                    assert_eq!(s.tree.concrete_mount(close_owner), Some(close_mount));
                    assert!(!Arc::ptr_eq(&canonical_close, &s.frames.local_fragment(close_owner).unwrap()));
                    document_tabs_caption(&s, "Live Record 2 λ");
                    assert_eq!(s.screen.borrow().records, before);
                    assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
                    // Compare cold and warm retained composition; this is not paint_tree traversal.
                    let mut triggers = Vec::new();
                    let mut cold_cache = app::RetainedSceneCache::default();
                    let cold = app::build_scene_reusing(
                        &mut s.tree,
                        s.root,
                        Constraints::tight(s.allocation),
                        &s.app.context.theme,
                        &mut s.text,
                        &halcyon::core::icons::builtin_registry(),
                        s.frames.frame_time_ms,
                        0.0,
                        &mut s.frames.transition_layer,
                        &mut s.frames.active_layout_transitions,
                        None,
                        scale,
                        None,
                        &mut Default::default(),
                        None,
                        None,
                        true,
                        &mut triggers,
                        TooltipSceneInput::Explicit(None),
                        s.domains.primary_state().focus_manager.focused(),
                        s.domains.primary_state().keyboard_mode,
                        Some((&s.domains, WindowId::PRIMARY)),
                        true,
                        &mut None,
                        &mut cold_cache,
                        None,
                    )
                    .scene
                    .unwrap();
                    let plan = DrawPlanBuilder::new()
                        .build_multi(&HashMap::from([(surface, cold)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                        .unwrap();
                    let cold = renderer.compile_multi(&plan).unwrap().expect_ready("cold retained current workspace");
                    assert!(
                        read_compiled_surface(&renderer, &cold, surface).unwrap() == changed,
                        "cold and warm retained current projections have identical pixels"
                    );
                    s.router
                        .cancel_pointer_session_with_tree(&mut s.tree, PointerId::MOUSE, CancellationReason::SystemCancel, s.domains.primary_state_mut());
                    s.mouse_button_at(&mut clock, first, RawButtonState::Released);
                    s.tree.request_widget_enabled_handle(&close, true).unwrap();
                    s.screen.borrow_mut().tabs_dirty = true;
                    s.settle();
                    render(&mut s, &mut renderer, "06-cancelled");
                    assert!(!s.last_needs_next_frame);
                    let target = s.tab_point(&bar, TabId(1));
                    s.begin_document_drag(&mut clock, TabId(2), target);
                    s.frame_now();
                    s.mouse_button_at(&mut clock, target, RawButtonState::Released);
                    s.settle();
                    render(&mut s, &mut renderer, "07-accepted-projection");
                    let mut reordered = before.clone();
                    let moved = reordered.remove(1);
                    reordered.insert(0, moved);
                    assert_eq!(s.screen.borrow().records, reordered);
                    assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
                    assert!(!s.last_needs_next_frame);
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn document_tabs_live_workspace_selected_rightward_actual_metal() {
        use crate::{
            compositor::{Compositor, SceneKey, SurfaceId},
            core::{
                event::{CancellationReason, PointerId},
                scene::{SceneGraph, SceneNode},
            },
            renderer::{DrawPlanBuilder, mesh_cache::MeshCache, wgpu_renderer::WgpuRenderer},
        };
        use std::{
            collections::HashMap,
            io::Write,
            sync::{
                Arc,
                atomic::{AtomicBool, Ordering},
            },
        };
        fn read_compiled_surface(renderer: &WgpuRenderer, compiled: &crate::renderer::MultiTargetDrawPlan, surface_id: SurfaceId) -> Option<Vec<u8>> {
            let gpu = renderer.gpu_resources();
            let descriptor = compiled.get_target(surface_id).expect("compiled target descriptor");
            let (width, height) = descriptor.physical_size;
            let output = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label:                          Some("SPEC-HAL-359 output"),
                size:                           wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count:                1,
                sample_count:                   1,
                dimension:                      wgpu::TextureDimension::D2,
                format:                         gpu.format,
                usage:                          wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats:                   &[],
                texture_binding_view_dimension: None,
            });
            let render = renderer.encode_compiled_target_for_test(compiled, surface_id, &output.create_view(&wgpu::TextureViewDescriptor::default()))?;

            let unpadded_bytes_per_row = width * 4;
            let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
            let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label:              Some("SPEC-HAL-359 readback"),
                size:               u64::from(padded_bytes_per_row * height),
                usage:              wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut copy = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("SPEC-HAL-359 copy"),
            });
            copy.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture:   &output,
                    mip_level: 0,
                    origin:    wgpu::Origin3d::ZERO,
                    aspect:    wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset:         0,
                        bytes_per_row:  Some(padded_bytes_per_row),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            renderer.submit_compiled_target_for_test(render);
            gpu.queue.submit([copy.finish()]);

            let done = Arc::new(AtomicBool::new(false));
            let succeeded = Arc::new(AtomicBool::new(false));
            let done_for_callback = done.clone();
            let succeeded_for_callback = succeeded.clone();
            let slice = readback.slice(..);
            slice.map_async(wgpu::MapMode::Read, move |result| {
                succeeded_for_callback.store(result.is_ok(), Ordering::Release);
                done_for_callback.store(true, Ordering::Release);
            });
            while !done.load(Ordering::Acquire) {
                let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            }
            assert!(succeeded.load(Ordering::Acquire), "SPEC-HAL-359 readback failed");

            let mapped = slice.get_mapped_range().expect("mapped readback range");
            let mut rgba = Vec::with_capacity((width * height * 4) as usize);
            for row in 0..height as usize {
                let start = row * padded_bytes_per_row as usize;
                let end = start + unpadded_bytes_per_row as usize;
                for pixel in mapped[start..end].chunks_exact(4) {
                    match gpu.format {
                        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                            rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
                        }
                        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {
                            rgba.extend_from_slice(pixel);
                        }
                        format => panic!("unsupported SPEC-HAL-359 target format {format:?}"),
                    }
                }
            }
            drop(mapped);
            readback.unmap();
            Some(rgba)
        }
        fn omit_lifted_close(nodes: &[SceneNode], scope: crate::utils::id::TreeWidgetId) -> Vec<SceneNode> {
            nodes
                .iter()
                .filter_map(|node| {
                    let mut node = node.clone();
                    match &mut node {
                        SceneNode::RetainedFragment(f) => {
                            if f.control_subtree_member.is_some_and(|m| m.scope == scope && m.z_index == 32) {
                                return None;
                            }
                            f.children = Arc::from(omit_lifted_close(&f.children, scope));
                        }
                        SceneNode::Clip(n) => n.children = omit_lifted_close(&n.children, scope),
                        SceneNode::Scroll(n) => n.children = omit_lifted_close(&n.children, scope),
                        SceneNode::Layer(n) => n.children = omit_lifted_close(&n.children, scope),
                        _ => {}
                    }
                    Some(node)
                })
                .collect()
        }
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let output = std::env::temp_dir().join(format!("halcyon-document-tabs-right-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&output).unwrap();
        println!("document_tabs_right evidence_dir={}", output.display());
        let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).expect("actual ordinary Metal adapter");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        for (dark, theme_name) in [(false, "light"), (true, "dark")] {
            for (logical_width, allocation_name) in [(1100u32, "normal"), (700u32, "constrained")] {
                for &scale in if logical_width == 700 { &[1.0f32, 2.0, 1.25][..] } else { &[1.0f32, 2.0][..] } {
                    let height = 850u32;
                    let (pw, ph) = ((logical_width as f32 * scale) as u32, (height as f32 * scale) as u32);
                    let viewport = RectF::new(0.0, 0.0, logical_width as f32, height as f32);
                    let mut compositor = Compositor::new(viewport);
                    let surface = compositor.create_surface(0, viewport, SceneKey::BASE);
                    renderer.register_headless_render_target(surface, (pw, ph), scale).unwrap();
                    let mut s = Scenario::new();
                    s.scale = scale;
                    s.allocation = Size::new(logical_width as f32, height as f32);
                    s.settle();
                    if dark {
                        let toggle = s.named_button("Light / Dark");
                        s.click_handle(&toggle);
                        s.settle();
                    }
                    let mut clock = Instant::now();
                    if scale == 1.25 {
                        let add = s.named_button("Add");
                        for _ in 0..8 {
                            let point = s.center(&add);
                            s.mouse_click_at(&mut clock, point);
                            s.settle();
                        }
                        let bar = s.document_bar();
                        let node = s.tree.resolve_widget(&bar).unwrap();
                        let area = s
                            .tree
                            .widget_handle::<crate::widgets::scroll_area::ScrollArea>(s.tree.parent(node).unwrap())
                            .unwrap();
                        s.tree
                            .update_widget(&area, |area, effects| {
                                area.scroll_to(40.0, 0.0);
                                effects.invalidate_layout();
                            })
                            .unwrap();
                        s.settle();
                        let point = s.tab_point(&bar, TabId(1));
                        s.mouse_click_at(&mut clock, point);
                        s.settle();
                        assert!(s.tree.cumulative_scroll_offset(node).0 > 0.0, "fractional-DPR frame must have real nonzero ScrollArea translation");
                        assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
                    }
                    let bar = s.document_bar();
                    let bar_node = s.tree.resolve_widget(&bar).unwrap();
                    let bar_owner = s.tree.widget_id_for_node(bar_node).unwrap();
                    let close = s.screen.borrow().mounted.as_ref().unwrap().documents.close_handle(TabId(1)).unwrap();
                    let close_node = s.tree.resolve_widget(&close).unwrap();
                    let close_owner = s.tree.widget_id_for_node(close_node).unwrap();
                    let close_mount = s.tree.concrete_mount(close_owner).unwrap();
                    let render = |s: &mut Scenario, renderer: &mut WgpuRenderer, name: &str| {
                        let scene = s.rendered_scene.as_ref().unwrap().clone();
                        let plan = DrawPlanBuilder::new()
                            .build_multi(&HashMap::from([(surface, scene.clone())]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                            .unwrap();
                        let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("actual live document-tab frame");
                        let rgba = read_compiled_surface(renderer, &compiled, surface).unwrap();
                        assert!(rgba.chunks_exact(4).all(|p| p[3] == 255));
                        let path = output.join(format!("{theme_name}-{allocation_name}-{scale}x-{name}.ppm"));
                        let mut file = std::io::BufWriter::new(std::fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap());
                        write!(file, "P6\n{pw} {ph}\n255\n").unwrap();
                        for pixel in rgba.chunks_exact(4) {
                            file.write_all(&pixel[..3]).unwrap();
                        }
                        file.flush().unwrap();
                        if let Some((pose, lift)) = s.tree.document_tab_close_pose(close_node) {
                            assert!(lift.is_some());
                            let geometry = s.tree.get_absolute_paint_rect(close_node).unwrap();
                            let scroll = s.tree.cumulative_scroll_offset(close_node);
                            let moved = geometry.translate(pose.0 - scroll.0, pose.1 - scroll.1);
                            let mut reference = scene.clone();
                            reference.root = omit_lifted_close(&reference.root, bar_owner);
                            let plan = DrawPlanBuilder::new()
                                .build_multi(&HashMap::from([(surface, reference)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                                .unwrap();
                            let reference = renderer
                                .compile_multi(&plan)
                                .unwrap()
                                .expect_ready("same current source with only the lifted Close removed");
                            let without_close = read_compiled_surface(renderer, &reference, surface).unwrap();
                            let mut changed = 0;
                            for y in ((moved.y.max(0.0) * scale).ceil() as u32)..((moved.bottom().min(height as f32) * scale).floor() as u32) {
                                for x in ((moved.x.max(0.0) * scale).ceil() as u32)..((moved.right().min(logical_width as f32) * scale).floor() as u32) {
                                    let at = ((y * pw + x) * 4) as usize;
                                    changed += usize::from(rgba[at..at + 3] != without_close[at..at + 3]);
                                }
                            }
                            assert!(changed >= 4, "the same current Close must really render above the lifted face, not disappear below it: {name} {changed}");
                            println!(
                                "document_tabs_right_frame {theme_name}/{allocation_name}/{scale}/{name} close_pose={pose:?} close_rect={moved:?} close_pixels={changed} main_prefix=32/16"
                            );
                        }
                        rgba
                    };
                    s.settle();
                    assert_eq!(
                        s.frames.active_layout_transitions.active_count(),
                        0,
                        "baseline must have completed the genuine preceding theme/record layout transitions"
                    );
                    let baseline = render(&mut s, &mut renderer, "01-initial");
                    let before = s.screen.borrow().records.clone();
                    let geometry = s.workspace_geometry();
                    let bottom = s.tree.get_absolute_paint_rect(bar_node).unwrap().bottom() + 4.0;
                    let canonical_close = s.frames.local_fragment(close_owner).unwrap();
                    let target_close = s.screen.borrow().mounted.as_ref().unwrap().documents.close_handle(TabId(2)).unwrap();
                    let first = s.center(&target_close);
                    s.begin_document_drag(&mut clock, TabId(1), Point::new(first.x + 0.25, first.y));
                    s.frame_now();
                    let now = s.elapsed;
                    let epoch = s.tree.node(bar_node).unwrap().layout_epoch;
                    render(&mut s, &mut renderer, "02-current-pointer");
                    assert!(s.frame_at(now + 0.11, 0.11));
                    let middle = render(&mut s, &mut renderer, "03-sliding-neighbor");
                    assert!(s.frame_at(now + 0.25, 0.14));
                    let settled = render(&mut s, &mut renderer, "04-settled-pointer");
                    assert!(middle != settled, "actual intermediate neighbor pixels differ from its settled position");
                    assert!(!s.last_needs_next_frame);
                    assert!(Arc::ptr_eq(&canonical_close, &s.frames.local_fragment(close_owner).unwrap()));
                    assert_eq!(s.tree.node(bar_node).unwrap().layout_epoch, epoch);
                    // Full-workspace lower content remains unchanged throughout preview.
                    let start = ((bottom * scale).ceil() as usize) * pw as usize * 4;
                    assert!(&baseline[start..] == &middle[start..], "the genuine settled pane is pixel-identical during neighbor interpolation");
                    assert!(&baseline[start..] == &settled[start..], "the genuine settled pane is pixel-identical after neighbor interpolation");
                    s.assert_workspace_geometry(&geometry);
                    // Refresh genuine current metadata and the same Button while the pointer is stationary.
                    s.tree
                        .update_widget(&bar, |bar, effects| {
                            let mut entries = bar.entries().to_vec();
                            let e = entries.iter_mut().find(|e| e.id == TabId(1)).unwrap();
                            e.label = "Live Record 1 λ".into();
                            assert_ne!(e.icon, Some(halcyon::core::icon::IconId::FOLDER));
                            e.icon = Some(halcyon::core::icon::IconId::FOLDER);
                            e.display = TabDisplay::TextAndIcon;
                            e.dirty = !e.dirty;
                            e.description = e.dirty.then(|| "Current unsaved document".into());
                            bar.set_entries(TabEntries::try_new(entries).unwrap());
                            effects.invalidate_layout();
                        })
                        .unwrap();
                    s.tree.request_widget_enabled_handle(&close, false).unwrap();
                    s.frame_now();
                    let changed = render(&mut s, &mut renderer, "05-stationary-current-content");
                    assert!(changed != settled, "stationary content update changes actual pixels");
                    assert_eq!(s.tree.concrete_mount(close_owner), Some(close_mount));
                    assert!(!Arc::ptr_eq(&canonical_close, &s.frames.local_fragment(close_owner).unwrap()));
                    document_tabs_caption(&s, "Live Record 1 λ");
                    assert_eq!(s.screen.borrow().records, before);
                    assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
                    // Compare cold and warm retained composition; this is not paint_tree traversal.
                    let mut triggers = Vec::new();
                    let mut cold_cache = app::RetainedSceneCache::default();
                    let cold = app::build_scene_reusing(
                        &mut s.tree,
                        s.root,
                        Constraints::tight(s.allocation),
                        &s.app.context.theme,
                        &mut s.text,
                        &halcyon::core::icons::builtin_registry(),
                        s.frames.frame_time_ms,
                        0.0,
                        &mut s.frames.transition_layer,
                        &mut s.frames.active_layout_transitions,
                        None,
                        scale,
                        None,
                        &mut Default::default(),
                        None,
                        None,
                        true,
                        &mut triggers,
                        TooltipSceneInput::Explicit(None),
                        s.domains.primary_state().focus_manager.focused(),
                        s.domains.primary_state().keyboard_mode,
                        Some((&s.domains, WindowId::PRIMARY)),
                        true,
                        &mut None,
                        &mut cold_cache,
                        None,
                    )
                    .scene
                    .unwrap();
                    let plan = DrawPlanBuilder::new()
                        .build_multi(&HashMap::from([(surface, cold)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                        .unwrap();
                    let cold = renderer.compile_multi(&plan).unwrap().expect_ready("cold retained current workspace");
                    assert!(
                        read_compiled_surface(&renderer, &cold, surface).unwrap() == changed,
                        "cold and warm retained current projections have identical pixels"
                    );
                    s.router
                        .cancel_pointer_session_with_tree(&mut s.tree, PointerId::MOUSE, CancellationReason::SystemCancel, s.domains.primary_state_mut());
                    s.mouse_button_at(&mut clock, first, RawButtonState::Released);
                    s.tree.request_widget_enabled_handle(&close, true).unwrap();
                    s.screen.borrow_mut().tabs_dirty = true;
                    s.settle();
                    render(&mut s, &mut renderer, "06-cancelled");
                    assert!(!s.last_needs_next_frame);
                    let target = s.center(&target_close);
                    s.begin_document_drag(&mut clock, TabId(1), target);
                    s.frame_now();
                    s.mouse_button_at(&mut clock, target, RawButtonState::Released);
                    s.settle();
                    render(&mut s, &mut renderer, "07-accepted-projection");
                    let mut reordered = before.clone();
                    let moved = reordered.remove(1);
                    reordered.insert(0, moved);
                    assert_eq!(s.screen.borrow().records, reordered);
                    assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
                    assert!(!s.last_needs_next_frame);
                }
            }
        }
    }

    #[test]
    fn document_tabs_live_current_content_neighbor_retarget_and_passive_restore() {
        use crate::core::{
            event::{CancellationReason, PointerId},
            icon::IconId,
            scene::SceneNode,
        };
        use std::sync::Arc;
        let mut s = Scenario::new();
        let mut clock = Instant::now();
        // Use only the consumer's ordinary Add control to exercise its real
        // accelerated-grid admission, including uncrossed Close occurrences.
        let add = s.named_button("Add");
        while s.tree.node_count() < crate::core::hit_test::HIT_TEST_ACCEL_THRESHOLD {
            let point = s.center(&add);
            s.mouse_click_at(&mut clock, point);
            s.settle();
        }
        let bar = s.document_bar();
        let viewport = s.tree.parent(s.tree.resolve_widget(&bar).unwrap()).unwrap();
        let area = s.tree.widget_handle::<crate::widgets::scroll_area::ScrollArea>(viewport).unwrap();
        s.tree
            .update_widget(&area, |area, effects| {
                area.scroll_to(0.0, 0.0);
                effects.invalidate_layout();
            })
            .unwrap();
        s.settle();
        let second = s.tab_point(&bar, TabId(2));
        s.mouse_click_at(&mut clock, second);
        s.settle();
        let field = s.field(false);
        let draft = s.text_at(&mut clock, &field, " inactive live draft λ");
        s.settle();
        let first = s.tab_point(&bar, TabId(1));
        s.mouse_click_at(&mut clock, first);
        s.settle();
        let before = s.screen.borrow().records.clone();
        assert_eq!(before[1].draft, draft);
        let editor = s.screen.borrow().mounted.as_ref().unwrap().editor.clone();
        let editor_mount = s.tree.resolve_widget(&editor).unwrap();
        let closes = [TabId(1), TabId(2)].map(|id| s.screen.borrow().mounted.as_ref().unwrap().documents.close_handle(id).unwrap());
        let all_closes: Vec<_> = {
            let screen = s.screen.borrow();
            screen
                .records
                .iter()
                .map(|record| screen.mounted.as_ref().unwrap().documents.close_handle(TabId(record.id.0)).unwrap())
                .collect()
        };
        let close_nodes = closes.each_ref().map(|h| s.tree.resolve_widget(h).unwrap());
        let close_owners = close_nodes.map(|n| s.tree.widget_id_for_node(n).unwrap());
        let old_close = closes.each_ref().map(|h| {
            s.frames
                .local_fragment(s.tree.widget_id_for_node(s.tree.resolve_widget(h).unwrap()).unwrap())
                .unwrap()
        });
        let geometry = s.workspace_geometry();
        let origin = document_tabs_caption(&s, "Record 2").0.position;
        s.begin_document_drag(&mut clock, TabId(2), first);
        s.frame_now();
        let now = s.elapsed;
        let bar_node = s.tree.resolve_widget(&bar).unwrap();
        let bar_owner = s.tree.widget_id_for_node(bar_node).unwrap();
        let epoch = s.tree.node(bar_node).unwrap().layout_epoch;
        let source_pose = s.tree.document_tab_close_pose(close_nodes[1]).unwrap().0;
        assert!(source_pose.0 < -20.0);
        let caption = document_tabs_caption(&s, "Record 2");
        assert_eq!(caption.0.position.x, origin.x + source_pose.0, "source caption uses the exact current pointer pose immediately");
        assert_eq!(caption.0.z_index, 30);
        assert_eq!(caption.1, (0.0, 0.0), "only the real Close needs the engine fragment transport");
        let initial_neighbor = s.tree.document_tab_close_pose(close_nodes[0]).unwrap().0.0;
        assert_eq!(initial_neighbor, 0.0);
        assert!(s.tree.any_widget_needs_animation(), "the existing widget demand requires the neighbor's next real Animation sample");
        document_tabs_assert_passive_closes(&mut s, &all_closes);
        assert!(s.frame_at(now + 0.11, 0.11));
        let middle = s.tree.document_tab_close_pose(close_nodes[0]).unwrap().0.0;
        assert!(middle > 0.0);
        let reversed = Point::new(second.x + 0.5, second.y);
        s.mouse_move_at(&mut clock, first, reversed);
        assert!(s.frame_at(now + 0.11, 0.0));
        assert_eq!(s.tree.document_tab_close_pose(close_nodes[0]).unwrap().0.0, middle, "in-flight retarget starts from this frame's sample");
        assert!(s.frame_at(now + 0.22, 0.11));
        let returning = s.tree.document_tab_close_pose(close_nodes[0]).unwrap().0.0;
        assert!(returning > 0.0 && returning < middle);
        let held = Point::new(first.x + 0.5, first.y);
        s.mouse_move_at(&mut clock, reversed, held);
        assert!(s.frame_at(now + 0.22, 0.0));
        assert_eq!(s.tree.document_tab_close_pose(close_nodes[0]).unwrap().0.0, returning, "second reversal does not jump to the old target");
        assert!(s.frame_at(now + 0.33, 0.11));
        assert!(s.tree.document_tab_close_pose(close_nodes[0]).unwrap().0.0 > returning);
        assert!(s.frame_at(now + 0.47, 0.14));
        let settled = s.tree.document_tab_close_pose(close_nodes[0]).unwrap().0.0;
        assert!(settled > middle);
        assert!(!s.last_needs_next_frame, "stationary settled preview quiesces");
        assert!(!s.tree.any_widget_needs_animation());
        for (index, owner) in close_owners.into_iter().enumerate() {
            assert!(
                Arc::ptr_eq(&old_close[index], &s.frames.local_fragment(owner).unwrap()),
                "clean canonical Close is reused, not repainted or rasterized on motion"
            );
        }
        assert_eq!(s.tree.node(bar_node).unwrap().layout_epoch, epoch);
        s.assert_workspace_geometry(&geometry);
        let leaves = document_tabs_leaves(&s.rendered_scene.as_ref().unwrap().root);
        assert!(
            leaves
                .iter()
                .any(|(_, pose, members)| *pose == source_pose && members.iter().map(|m| m.z_index).collect::<Vec<_>>().windows(2).any(|p| p == [32, 16])),
            "source Close prefixes Main 32 outside its original Main 16"
        );
        assert!(leaves.iter().any(|(n, _, _)| matches!(n, SceneNode::Rect(r) if r.z_index == 23)));
        assert!(leaves.iter().any(|(n, _, _)| matches!(n, SceneNode::Rect(r) if r.z_index == 40)));
        // Reverse before releasing: the new source follows immediately; the
        // neighbor retargets from its present sample rather than jumping back.
        let destination = Point::new(second.x + 0.5, second.y);
        s.mouse_move_at(&mut clock, first, destination);
        assert!(s.frame_at(now + 0.48, 0.01));
        let retargeted = s.tree.document_tab_close_pose(close_nodes[0]).unwrap().0.0;
        assert_eq!(retargeted, settled);
        assert!(s.frame_at(now + 0.59, 0.11));
        assert!(s.tree.document_tab_close_pose(close_nodes[0]).unwrap().0.0 < retargeted);
        assert!(s.frame_at(now + 0.73, 0.14));
        assert_eq!(s.tree.document_tab_close_pose(close_nodes[0]).unwrap().0.0, 0.0);
        document_tabs_assert_passive_closes(&mut s, &all_closes); // includes zero-offset neighbors
        let prior_ink: Vec<_> = document_tabs_leaves(&s.rendered_scene.as_ref().unwrap().root)
            .into_iter()
            .filter_map(|(n, _, _)| match n {
                SceneNode::Path(p) if p.z_index == 30 => Some(p.path.content_hash()),
                _ => None,
            })
            .collect();
        assert!(
            document_tabs_leaves(&s.rendered_scene.as_ref().unwrap().root)
                .iter()
                .any(|(n, _, _)| matches!(n,SceneNode::RoundedRect(r) if r.z_index==30)),
            "source initially carries its real dirty badge"
        );
        // No pointer event follows these content/appearance changes.
        s.tree
            .update_widget(&bar, |bar, effects| {
                let mut entries = bar.entries().to_vec();
                let entry = entries.iter_mut().find(|e| e.id == TabId(2)).unwrap();
                entry.label = "Live Record 2 λ".into();
                assert_ne!(entry.icon, Some(IconId::FOLDER));
                entry.icon = Some(IconId::FOLDER);
                entry.display = TabDisplay::TextAndIcon;
                assert!(entry.dirty);
                entry.dirty = false;
                entry.description = None;
                bar.set_entries(TabEntries::try_new(entries).unwrap());
                effects.invalidate_layout();
            })
            .unwrap();
        assert!(s.tree.read_widget(&closes[1], Button::is_enabled).unwrap());
        s.tree.request_widget_enabled_handle(&closes[1], false).unwrap();
        s.frame_now();
        let live = document_tabs_caption(&s, "Live Record 2 λ");
        assert_eq!(live.0.z_index, 30);
        assert!(!Arc::ptr_eq(&old_close[1], &s.frames.local_fragment(close_owners[1]).unwrap()));
        let leaves = document_tabs_leaves(&s.rendered_scene.as_ref().unwrap().root);
        assert!(leaves.iter().any(|(n, _, _)| matches!(n, SceneNode::Path(i) if i.z_index == 30)), "current icon replaces the same moving face");
        let next_ink: Vec<_> = leaves
            .iter()
            .filter_map(|(n, _, _)| match n {
                SceneNode::Path(p) if p.z_index == 30 => Some(p.path.content_hash()),
                _ => None,
            })
            .collect();
        assert_ne!(prior_ink, next_ink, "stationary source publishes the changed actual icon path");
        assert!(!leaves.iter().any(|(n, _, _)| matches!(n,SceneNode::RoundedRect(r) if r.z_index==30)), "the obsolete dirty badge is absent");
        assert!(!s.tree.read_widget(&closes[1], Button::is_enabled).unwrap());
        let current_close = s.frames.local_fragment(close_owners[1]).unwrap();
        let canonical_ink = |nodes: &[SceneNode]| {
            document_tabs_leaves(nodes)
                .into_iter()
                .filter_map(|(n, _, _)| match n {
                    SceneNode::Path(p) => Some((p.path.content_hash(), p.color)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_ne!(canonical_ink(&old_close[1]), canonical_ink(&current_close), "ordinary disabled appearance must really change the current Close paint");
        let lifted_ink: Vec<_> = leaves
            .iter()
            .filter_map(|(n, _, members)| match n {
                SceneNode::Path(p) if members.iter().any(|m| m.scope == bar_owner && m.z_index == 32) => Some((p.path.content_hash(), p.color)),
                _ => None,
            })
            .collect();
        assert_eq!(lifted_ink, canonical_ink(&current_close), "lifted Close uses the exact current ordinary canonical paint, not the old appearance");
        assert_eq!(s.tree.resolve_widget(&editor).unwrap(), editor_mount);
        assert_eq!(s.screen.borrow().records, before);
        assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
        assert!(s.screen.borrow().reorder_sink.take().is_none());
        s.router
            .cancel_pointer_session_with_tree(&mut s.tree, PointerId::MOUSE, CancellationReason::SystemCancel, s.domains.primary_state_mut());
        s.mouse_button_at(&mut clock, destination, RawButtonState::Released);
        s.tree.request_widget_enabled_handle(&closes[1], true).unwrap();
        s.settle();
        assert!(!s.tree.read_widget(&bar, TabBar::reorder_preview_active).unwrap());
        assert!(!s.last_needs_next_frame);
        assert!(!s.tree.read_widget(&bar, Widget::needs_update).unwrap());
        assert_eq!(s.screen.borrow().records, before);
        s.tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, s.allocation.width, s.allocation.height));
        for close in &closes {
            let point = s.center(close);
            let owner = s.tree.widget_id_for_node(s.tree.resolve_widget(close).unwrap()).unwrap();
            assert!(!s.tree.document_tab_passive_node(s.tree.resolve_widget(close).unwrap()));
            assert_eq!(s.tree.hit_test_for_routing_in_root(point.x, point.y, Some(s.root)).unwrap().0.widget_id, owner);
            assert_eq!(s.tree.hit_test_in_subtree(point.x, point.y, s.root).unwrap().widget_id, owner);
        }
        assert_eq!(s.tree.widget_id_for_node(bar_node), Some(bar_owner));
        // Retire actual running handles, including the input callback path with
        // no Animation capability, and restore an already rebuilt passive grid.
        for disable in [false, true] {
            s.screen.borrow_mut().tabs_dirty = true;
            s.settle();
            let point = s.tab_point(&bar, TabId(1));
            s.begin_document_drag(&mut clock, TabId(2), point);
            s.frame_now();
            let time = s.elapsed;
            assert!(s.frame_at(time + 0.05, 0.05));
            assert!(s.tree.read_widget(&bar, Widget::needs_animation).unwrap());
            document_tabs_assert_passive_closes(&mut s, &all_closes);
            if disable {
                s.tree
                    .update_widget(&bar, |bar, effects| {
                        bar.set_disabled(true);
                        effects.invalidate_paint();
                    })
                    .unwrap();
            } else {
                s.router
                    .cancel_pointer_session_with_tree(&mut s.tree, PointerId::MOUSE, CancellationReason::SystemCancel, s.domains.primary_state_mut());
            }
            s.frame_now();
            assert!(!s.tree.read_widget(&bar, TabBar::reorder_preview_active).unwrap());
            assert!(!s.tree.read_widget(&bar, Widget::needs_update).unwrap());
            assert!(!s.tree.any_widget_needs_animation(), "cancelled preview cannot retain future widget frame demand");
            let restored = s.center(&closes[0]);
            assert_eq!(
                s.tree.hit_test_for_routing_in_root(restored.x, restored.y, Some(s.root)).unwrap().0.widget_id,
                close_owners[0],
                "the previously passive grid must restore Close after the actual termination"
            );
            s.mouse_button_at(&mut clock, point, RawButtonState::Released);
            s.tree
                .update_widget(&bar, |bar, effects| {
                    bar.set_disabled(false);
                    effects.invalidate_paint();
                })
                .unwrap();
            s.settle();
            assert_eq!(s.screen.borrow().records, before);
        }
        let point = s.center(&closes[0]);
        s.mouse_click_at(&mut clock, point);
        s.settle();
        assert!(s.tree.resolve_widget(&closes[0]).is_err());
        assert_eq!(s.screen.borrow().closed, vec![before[0].clone()], "restored real Close delivers its unchanged explicit subject");
        let reopen = s.named_button("Reopen");
        let point = s.center(&reopen);
        s.mouse_click_at(&mut clock, point);
        s.settle();
        assert_eq!(s.screen.borrow().records.last(), Some(&before[0]));
        assert_eq!(s.screen.borrow().records.iter().find(|r| r.id == RecordId(2)).unwrap(), &before[1]);
    }

    #[test]
    fn document_tabs_mouse_reorder_preserves_real_record_content_and_closes() {
        let mut s = Scenario::new();
        let mut clock = Instant::now();
        let bar = s.document_bar();
        let second = s.tab_point(&bar, TabId(2));
        s.mouse_button_at(&mut clock, second, RawButtonState::Pressed);
        assert_eq!(s.screen.borrow().active, Some(RecordId(1)), "authored click waits for release");
        let node = s.tree.resolve_widget(&bar).unwrap();
        let abs = s.tree.get_absolute_paint_rect(node).unwrap();
        let scroll = s.tree.cumulative_scroll_offset(node);
        assert!(
            s.tree
                .tab_strip_visible_at(s.tree.widget_id_for_node(node).unwrap(), (second.x + scroll.0 - abs.x, second.y + scroll.1 - abs.y)),
            "actual host clip excludes the unallocated topology parent"
        );
        s.mouse_button_at(&mut clock, second, RawButtonState::Released);
        s.settle();
        assert_eq!(s.screen.borrow().active, Some(RecordId(2)));
        let field = s.field(false);
        let draft = s.text_at(&mut clock, &field, " inactive dirty λ");
        s.settle();
        let views = s
            .tree
            .iter_nodes()
            .find_map(|(node, widget)| {
                widget
                    .widget
                    .as_any()
                    .downcast_ref::<TabBar>()
                    .filter(|bar| bar.axis() == Axis::Vertical)
                    .map(|_| s.tree.widget_handle::<TabBar>(node).unwrap())
            })
            .unwrap();
        let view = s.tab_point(&views, TabId(1));
        s.mouse_click_at(&mut clock, view);
        s.settle();
        let first = s.tab_point(&bar, TabId(1));
        s.mouse_click_at(&mut clock, first);
        s.settle();
        {
            let mut screen = s.screen.borrow_mut();
            for record in &mut screen.records {
                record.caption = "Repeated caption".into();
            }
            screen.tabs_dirty = true;
        }
        s.settle();
        let before = s.screen.borrow().records.clone();
        assert_eq!(before[1].draft, draft);
        assert!(before[1].dirty());
        assert_eq!(before[1].view, ViewId(1));
        let editor = s.screen.borrow().mounted.as_ref().unwrap().editor.clone();
        let editor_node = s.tree.resolve_widget(&editor).unwrap();
        let close1 = s.screen.borrow().mounted.as_ref().unwrap().documents.close_handle(TabId(1)).unwrap();
        let close2 = s.screen.borrow().mounted.as_ref().unwrap().documents.close_handle(TabId(2)).unwrap();
        let closes = [s.tree.resolve_widget(&close1).unwrap(), s.tree.resolve_widget(&close2).unwrap()];
        assert_eq!(s.button_availability(&close2), ActionAvailability::Enabled);
        // Close remains independently available; the record owner refuses dirty closure.
        let suffix = s.center(&close2);
        let target = s.tab_point(&bar, TabId(1));
        s.mouse_button_at(&mut clock, suffix, RawButtonState::Pressed);
        s.mouse_move_at(&mut clock, suffix, target);
        s.mouse_button_at(&mut clock, target, RawButtonState::Released);
        s.settle();
        assert_eq!(s.screen.borrow().records, before);
        s.begin_document_drag(&mut clock, TabId(2), target);
        assert_eq!(s.screen.borrow().records, before);
        assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
        s.mouse_button_at(&mut clock, target, RawButtonState::Released);
        s.settle();
        assert_eq!(s.screen.borrow().records, vec![before[1].clone(), before[0].clone()]);
        assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
        assert_eq!(s.tree.resolve_widget(&editor).unwrap(), editor_node);
        assert_eq!([s.tree.resolve_widget(&close1).unwrap(), s.tree.resolve_widget(&close2).unwrap()], closes);
        assert_eq!(s.tree.read_widget(&bar, |bar| bar.roving_target()).unwrap(), Some(TabId(2)));
        // A visible Close suffix may be a destination, never the source action.
        let end = s.center(&close1);
        s.begin_document_drag(&mut clock, TabId(2), end);
        s.mouse_button_at(&mut clock, end, RawButtonState::Released);
        s.settle();
        assert_eq!(s.screen.borrow().records, before);
        assert_eq!(s.tree.resolve_widget(&editor).unwrap(), editor_node);
        let end = s.center(&close2);
        s.begin_document_drag(&mut clock, TabId(2), end);
        s.mouse_button_at(&mut clock, end, RawButtonState::Released);
        s.settle();
        assert_eq!(s.screen.borrow().records, before, "effective no-op is inert");
        let first = s.tab_point(&bar, TabId(1));
        s.begin_document_drag(&mut clock, TabId(2), first);
        s.mouse_button_at(&mut clock, first, RawButtonState::Released);
        s.settle();
        let point = s.center(&close1);
        s.mouse_click_at(&mut clock, point);
        s.settle();
        assert_eq!(s.screen.borrow().records, vec![before[1].clone()]);
        assert_eq!(s.screen.borrow().closed, vec![before[0].clone()], "moved real Close delivers its explicit subject");
        assert!(s.tree.resolve_widget(&close1).is_err());
        let reopen = s.named_button("Reopen");
        let point = s.center(&reopen);
        s.mouse_click_at(&mut clock, point);
        s.settle();
        assert_eq!(s.screen.borrow().records, vec![before[1].clone(), before[0].clone()]);
        assert_eq!(s.screen.borrow().active, Some(RecordId(2)));
        assert!(s.screen.borrow().closed.is_empty());
    }

    #[test]
    fn document_tabs_mouse_reorder_duplicate_edges_and_live_caption_projection() {
        let mut s = Scenario::new();
        let mut clock = Instant::now();
        let original = s.screen.borrow().records.clone();
        for click_count in [1, 2, 3] {
            let bar = s.document_bar();
            let target = s.tab_point(&bar, TabId(1));
            s.begin_document_drag(&mut clock, TabId(2), target);
            clock += std::time::Duration::from_millis(1);
            s.router.route_input_event(
                &mut s.tree,
                crate::core::event::FusedInputEvent::PointerDown {
                    window_id: WindowId::PRIMARY,
                    time: clock,
                    pos: target,
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                    click_count,
                },
                Some(s.root),
                &mut s.text,
                None,
                s.domains.primary_state_mut(),
                &mut s.app.context.registry.binding_registry,
            );
            s.mouse_button_at(&mut clock, target, RawButtonState::Released);
            s.settle();
            assert_eq!(s.screen.borrow().records, original, "duplicate/double/triple Down cannot complete an armed drag");
            assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
        }
        let bar = s.document_bar();
        let target = s.tab_point(&bar, TabId(1));
        s.begin_document_drag(&mut clock, TabId(2), target);
        clock += std::time::Duration::from_millis(1);
        s.router.route_input_event(
            &mut s.tree,
            crate::core::event::FusedInputEvent::TouchUp {
                window_id:  WindowId::PRIMARY,
                time:       clock,
                pointer_id: crate::core::event::PointerId(42),
                pos:        target,
                button:     PointerButton::Primary,
            },
            Some(s.root),
            &mut s.text,
            None,
            s.domains.primary_state_mut(),
            &mut s.app.context.registry.binding_registry,
        );
        assert!(s.screen.borrow().reorder_sink.take().is_none(), "another pointer's release cannot complete the Mouse drag");
        let owner = s.tree.widget_id_for_node(s.tree.resolve_widget(&bar).unwrap()).unwrap();
        assert_eq!(
            s.domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(crate::core::event::PointerId::MOUSE),
            Some(owner)
        );
        s.tree
            .update_widget(&bar, |bar, effects| {
                let mut entries = bar.entries().to_vec();
                for entry in &mut entries {
                    entry.label = "Same projected caption".into();
                }
                bar.set_entries(TabEntries::try_new(entries).unwrap());
                effects.invalidate_layout();
            })
            .unwrap();
        s.settle();
        let target = s.tab_point(&bar, TabId(1));
        s.mouse_button_at(&mut clock, target, RawButtonState::Released);
        s.settle();
        assert_eq!(s.screen.borrow().records, vec![original[1].clone(), original[0].clone()], "caption-only projection keeps the live identity gesture");
        assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
        s.mouse_button_at(&mut clock, target, RawButtonState::Released);
        s.settle();
        assert_eq!(s.screen.borrow().records, vec![original[1].clone(), original[0].clone()], "completed release is one-shot");
    }

    #[test]
    fn document_tabs_mouse_reorder_current_clips_and_cancellation() {
        use crate::core::event::{CancellationReason, PhysicalKeyCode, PointerId};
        let mut s = Scenario::new();
        let mut clock = Instant::now();
        let bar = s.document_bar();
        let before = s.screen.borrow().records.clone();
        for cancel in 0..6 {
            let target = s.tab_point(&bar, TabId(1));
            s.begin_document_drag(&mut clock, TabId(2), target);
            match cancel {
                0 => s.key_at(&mut clock, KeyCode::Escape, PhysicalKeyCode::Escape),
                1 => s
                    .router
                    .cancel_pointer_session_with_tree(&mut s.tree, PointerId::MOUSE, CancellationReason::SystemCancel, s.domains.primary_state_mut()),
                2 => {
                    let peer = s.named_button("Add");
                    let owner = s.tree.widget_id_for_node(s.tree.resolve_widget(&peer).unwrap()).unwrap();
                    s.router.request_focus_for_widget(&mut s.tree, owner, s.domains.primary_state_mut());
                    assert_eq!(s.domains.primary_state().focus_manager.focused(), Some(owner), "actual enabled peer must receive focus");
                }
                3 => {
                    s.screen.borrow_mut().records.swap(0, 1);
                    s.screen.borrow_mut().tabs_dirty = true;
                    s.settle();
                }
                4 => {
                    s.tree
                        .update_widget(&bar, |bar, effects| {
                            let mut entries = bar.entries().to_vec();
                            let index = entries.iter().position(|entry| entry.id == TabId(2)).unwrap();
                            entries[index].enabled = false;
                            bar.set_entries(TabEntries::try_new(entries).unwrap());
                            effects.invalidate_layout();
                        })
                        .unwrap();
                    s.settle();
                }
                _ => {
                    s.tree
                        .update_widget(&bar, |bar, effects| {
                            bar.set_disabled(true);
                            effects.invalidate_paint();
                        })
                        .unwrap();
                }
            }
            s.mouse_button_at(&mut clock, target, RawButtonState::Released);
            s.settle();
            let expected = if cancel >= 3 { vec![before[1].clone(), before[0].clone()] } else { before.clone() };
            assert_eq!(s.screen.borrow().records, expected, "cancel {cancel} cannot revive on stale Up");
            assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
            s.tree
                .update_widget(&bar, |bar, effects| {
                    bar.set_disabled(false);
                    effects.invalidate_paint();
                })
                .unwrap();
            s.screen.borrow_mut().tabs_dirty = true;
            s.settle();
        }
        let bar = s.document_bar();
        let disabled = s.tab_point(&bar, TabId(2));
        s.tree
            .update_widget(&bar, |bar, effects| {
                let mut entries = bar.entries().to_vec();
                entries[0].enabled = false;
                bar.set_entries(TabEntries::try_new(entries).unwrap());
                effects.invalidate_layout();
            })
            .unwrap();
        s.settle();
        let target = s.tab_point(&bar, TabId(1));
        s.mouse_button_at(&mut clock, disabled, RawButtonState::Pressed);
        s.mouse_move_at(&mut clock, disabled, target);
        s.mouse_button_at(&mut clock, target, RawButtonState::Released);
        s.settle();
        assert_eq!(s.screen.borrow().records, vec![before[1].clone(), before[0].clone()]);
        s.screen.borrow_mut().tabs_dirty = true;
        s.settle();
        // Real overflow under the existing composed ScrollArea, not a local drag offset.
        let add = s.named_button("Add");
        for _ in 0..6 {
            let point = s.center(&add);
            s.mouse_button_at(&mut clock, point, RawButtonState::Pressed);
            s.mouse_button_at(&mut clock, point, RawButtonState::Released);
            s.settle();
        }
        s.allocation = Size::new(700.0, 850.0);
        s.settle();
        let bar = s.document_bar();
        let node = s.tree.resolve_widget(&bar).unwrap();
        let viewport = s.tree.parent(node).unwrap();
        let area = s.tree.widget_handle::<crate::widgets::scroll_area::ScrollArea>(viewport).unwrap();
        s.tree
            .update_widget(&area, |area, effects| {
                area.scroll_to(200.0, 0.0);
                effects.invalidate_layout();
            })
            .unwrap();
        s.settle();
        assert!(s.tree.cumulative_scroll_offset(node).0 > 0.0);
        let source = s.tree.read_widget(&bar, |bar| bar.entries()[3].id).unwrap();
        let origin = s.tab_point(&bar, source);
        let outside = Point::new(-20.0, origin.y);
        let before = s.screen.borrow().records.clone();
        s.begin_document_drag(&mut clock, source, outside);
        s.mouse_button_at(&mut clock, outside, RawButtonState::Released);
        s.settle();
        assert_eq!(s.screen.borrow().records, before, "captured off-strip drop cannot reach clipped geometry");
        let target = s.tab_point(&bar, s.tree.read_widget(&bar, |bar| bar.entries()[2].id).unwrap());
        s.begin_document_drag(&mut clock, source, target);
        s.mouse_button_at(&mut clock, target, RawButtonState::Released);
        s.settle();
        let mut reordered = before.clone();
        let moved = reordered.remove(3);
        reordered.insert(2, moved);
        assert_eq!(s.screen.borrow().records, reordered, "nonzero-scroll destination uses current displayed cells exactly once");
        assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
    }

    #[test]
    fn action_publication_shares_qualified_facts_and_scopes_owner_invalidation_records_workspace_commands() {
        let mut s = Scenario::new();
        let (pinned, strip, application, group, toolbar) = {
            let screen = s.screen.borrow();
            let m = screen.mounted.as_ref().unwrap();
            (m.pinned_bar.action(PIN_APPLY).unwrap().clone(), m.pinned_bar.strip.clone(), m.application.clone(), m.band.controls.apply.clone(), m.band.toolbar.clone())
        };
        assert!(matches!(s.button_availability(&pinned), ActionAvailability::Disabled(_)));
        let field = s.field(false);
        let first = s.type_text(&field, " first unsaved");
        s.settle();
        assert_eq!(s.button_availability(&pinned), ActionAvailability::Enabled);
        assert_eq!(s.button_availability(&group), ActionAvailability::Enabled);
        let old_token = s.button_token(&pinned);
        s.screen.borrow().document_sink.set(Some(TabId(2)));
        s.settle();
        let field = s.field(false);
        let menu_value = s.type_text(&field, " menu value");
        s.settle();
        assert!(
            s.screen.borrow().records[1].dirty(),
            "actual field {menu_value:?}, records {:?}, keyboard {:?}, focus {:?}",
            s.screen.borrow().records,
            s.domains.primary_state().keyboard_mode,
            s.domains.primary_state().focus_manager.focused()
        );
        let menu = s.app.context.menu_model.as_ref().unwrap();
        let activation = menu.activation_for(1).unwrap();
        s.app.context.queue_menu_action(activation);
        s.settle();
        assert_eq!(s.screen.borrow().records[1].committed, menu_value);
        assert!(matches!(s.button_availability(&pinned), ActionAvailability::Disabled(_)));
        let owner = s.tree.node(s.tree.resolve_widget(&pinned).unwrap()).unwrap().id;
        s.tree.push_action_activation(owner, old_token, None);
        s.settle();
        assert_eq!(s.screen.borrow().records[0].committed, "Record 1 value", "old current-subject token cannot become a different record");
        for handle in [&pinned, &group] {
            let previous_committed = s.screen.borrow().records[1].committed.clone();
            let field = s.field(false);
            let value = s.type_text(&field, " next application");
            s.settle();
            assert_eq!(s.screen.borrow().active, Some(RecordId(2)));
            assert_eq!(s.screen.borrow().records[1].draft, value);
            assert_eq!(s.screen.borrow().records[1].committed, previous_committed);
            assert!(s.screen.borrow().records[1].dirty());
            assert_eq!(s.button_availability(handle), ActionAvailability::Enabled);
            s.click_handle(handle);
            s.settle();
            assert_eq!(s.screen.borrow().records[1].committed, value);
            assert!(!s.screen.borrow().records[1].dirty());
        }
        assert_eq!(s.screen.borrow().records[0].draft, first);
        for handle in [&pinned, &group] {
            assert!(s.tree.resolve_widget(handle).is_ok());
        }
        assert!(s.tree.resolve_widget(&strip).is_ok() && s.tree.resolve_widget(&toolbar).is_ok());
        let count = s
            .app
            .context
            .semantic_actions
            .discrete_presentations
            .iter()
            .filter(|e| e.mount.owner() == owner)
            .count();
        s.settle();
        s.settle();
        assert_eq!(
            s.app
                .context
                .semantic_actions
                .discrete_presentations
                .iter()
                .filter(|e| e.mount.owner() == owner)
                .count(),
            count
        );
        assert_eq!(count, 1, "persistent pinned enrollment is not repeated");

        // An actual opened Application occurrence freezes both row subjects.
        let field = s.field(false);
        s.type_text(&field, " frozen dirty");
        s.settle();
        s.click_handle(&application);
        s.settle();
        let menu_owner = s.tree.node(s.tree.resolve_widget(&application).unwrap()).unwrap().id;
        let entry = s.app.context.semantic_actions.dropdowns.iter().find(|e| e.mount.owner() == menu_owner).unwrap();
        let session = entry.session.expect("real opened Dropdown session");
        let frozen_apply = entry.rows.iter().find(|(id, _)| *id == 1).unwrap().1.presentation.as_ref().unwrap().activation;
        let frozen_close = entry.rows.iter().find(|(id, _)| *id == 2).unwrap().1.presentation.as_ref().unwrap().activation;
        // The application changes its own current record while the occurrence lives.
        s.screen.borrow().document_sink.set(Some(TabId(1)));
        s.settle();
        let before = s.screen.borrow().records.clone();
        s.tree.push_action_activation(menu_owner, frozen_apply, Some(session));
        s.settle();
        assert_eq!(s.screen.borrow().records, before, "frozen nonactive Apply is refused without fallback");
        // Close keeps the original explicit subject, including its dirty refusal.
        s.tree.push_action_activation(menu_owner, frozen_close, Some(session));
        s.settle();
        assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
        assert_eq!(s.screen.borrow().records, before);
        assert!(s.screen.borrow().notice.contains("Record 2 has unsaved changes"));
        let provider = s.screen.borrow().provider.clone().unwrap();
        s.screen.borrow().document_sink.set(Some(TabId(2)));
        s.settle();
        assert_eq!(
            s.app.invoke_action(
                &mut s.tree,
                ActionExposure::new(APPLY_DRAFT.request(()), ActionTarget::explicit(provider.clone(), ActionSubject::new(RecordId(2))))
            ),
            ActionOutcome::Handled
        );
        s.screen.borrow().document_sink.set(Some(TabId(1)));
        s.settle();
        s.tree.push_action_activation(menu_owner, frozen_close, Some(session));
        s.settle();
        assert_eq!(s.screen.borrow().records.len(), 1, "frozen open-menu Close still closes its exact now-clean nonactive subject");
        assert_eq!(s.screen.borrow().closed.last().unwrap().id, RecordId(2));
        assert_eq!(
            s.app
                .invoke_action(&mut s.tree, ActionExposure::new(CLOSE.request(()), ActionTarget::explicit(provider, ActionSubject::new(RecordId(2))))),
            ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime)
        );
        assert_eq!(s.screen.borrow().active, Some(RecordId(1)));
        assert_eq!(s.screen.borrow().records[0].draft, first);
    }

    #[test]
    fn action_widget_delivery_retires_restored_gates_and_dropdown_sessions_records_workspace_notes() {
        let mut s = Scenario::new();
        let (anchor, group, pinned, category, editor, split, related) = {
            let screen = s.screen.borrow();
            let m = screen.mounted.as_ref().unwrap();
            (
                m.band.controls.details.clone(),
                m.band.controls.record_group.clone(),
                m.pinned_bar.action(PIN_APPLY).unwrap().clone(),
                m.category.clone(),
                m.editor.clone(),
                m.band.controls.split_apply.clone(),
                m.band.controls.related.clone(),
            )
        };
        assert!(matches!(s.button_availability(&split), ActionAvailability::Disabled(_)));
        let records = s.screen.borrow().records.clone();
        s.click_handle(&related);
        s.settle();
        s.assert_related_open(&related);
        assert!(matches!(s.button_availability(&split), ActionAvailability::Disabled(_)));
        assert_eq!(s.screen.borrow().records, records, "secondary menu opening runs neither default nor Close");
        s.click_handle(&category);
        s.reconcile();
        s.settle(); // ordinary outside dismissal
        s.click_handle(&anchor);
        s.settle();
        let first_handle = s.screen.borrow().group_details.as_ref().expect("actual GroupDetails").handle.clone();
        assert_eq!(first_handle.status(), PopoverStatus::Open);
        assert!(s.tree.resolve_widget(&anchor).is_ok() && s.tree.resolve_widget(&group).is_ok());
        let field = s.assert_compact_details(&anchor);
        let note = s.type_text(&field, "Edit pending note λ");
        assert_eq!(note, "Edit pending note λ");
        assert_eq!(s.screen.borrow().group_notes, [String::new(), String::new()], "producer has not reached reducer");
        let peer_geometry = s.workspace_geometry();
        let inspect_point = s.tab_point(&category, TabId(1));
        s.click(inspect_point); // first outside press dismisses, never activates base
        s.reconcile();
        assert!(matches!(first_handle.status(), PopoverStatus::Closed(_)));
        s.click(inspect_point); // real category choice, still before owner settlement
        assert_eq!(s.screen.borrow().command_category, CommandCategory(0));
        s.frame_now();
        assert_eq!(s.screen.borrow().command_category, CommandCategory(1));
        s.assert_workspace_geometry(&peer_geometry);
        s.assert_command_deck();
        assert!(s.tree.layout_transition_store().has_previous(), "actual prior layout history participates in the first category frame");
        assert_eq!(s.screen.borrow().group_notes, [note.clone(), String::new()]);
        assert!(s.tree.resolve_widget(&anchor).is_err() && s.tree.resolve_widget(&group).is_err());
        assert!(s.tree.resolve_widget(&pinned).is_ok() && s.tree.resolve_widget(&editor).is_ok());
        assert!(s.screen.borrow().details_intent.borrow().is_none());
        let inspect = s.screen.borrow().mounted.as_ref().unwrap().band.controls.details.clone();
        s.click_handle(&inspect);
        s.settle();
        let field = s.assert_compact_details(&inspect);
        assert_eq!(s.tree.read_widget(&field, |f| f.text().to_owned()).unwrap(), "");
        let inspect_note = s.type_text(&field, "Inspect note λ");
        assert_eq!(inspect_note, "Inspect note λ");
        assert_ne!(inspect_note, note);
        // Ordinary Escape is dispatched through the actual App/session owner.
        s.key(KeyCode::Escape, crate::core::event::PhysicalKeyCode::Escape); // release TextField Capture
        s.settle();
        s.key(KeyCode::Escape, crate::core::event::PhysicalKeyCode::Escape); // dismiss the ordinary body
        s.settle();
        assert!(s.screen.borrow().group_details.is_none(), "ordinary Capture release then Escape retires body state after its values drain");
        assert_eq!(s.screen.borrow().group_notes, [note.clone(), inspect_note]);
        let edit_point = s.tab_point(&category, TabId(0));
        let category_node = s.tree.resolve_widget(&category).unwrap();
        let hit = s
            .tree
            .hit_test_for_routing_in_root(edit_point.x, edit_point.y, Some(s.root))
            .map(|(hit, _)| hit);
        assert!(
            hit.is_some(),
            "settled category point {edit_point:?}, geometry {:?}, root {:?}, mounted layout {:?}",
            s.tree.own_presentation_geometry(category_node, 1.0),
            s.tree.get_absolute_paint_rect(s.root),
            s.tree
                .get_absolute_paint_rect(s.tree.resolve_widget(&s.screen.borrow().mounted.as_ref().unwrap().layout).unwrap())
        );
        assert_eq!(hit.unwrap().widget_id, s.tree.node(category_node).unwrap().id, "settled real category hit");
        s.click(edit_point);
        assert_eq!(
            s.screen.borrow().category_sink.get(),
            Some(TabId(0)),
            "real category Down: mode {:?}, focus {:?}",
            s.domains.primary_state().keyboard_mode,
            s.domains.primary_state().focus_manager.focused()
        );
        s.settle();
        assert_eq!(s.screen.borrow().command_category, CommandCategory(0));
        let anchor = s.screen.borrow().mounted.as_ref().unwrap().band.controls.details.clone();
        s.click_handle(&anchor);
        s.settle();
        let field = s.field(true);
        assert_eq!(s.tree.read_widget(&field, |f| f.text().to_owned()).unwrap(), note);
        assert_eq!(s.screen.borrow().records, records);
    }

    #[test]
    fn action_widget_delivery_retires_restored_gates_and_dropdown_sessions_records_workspace_original_anchor() {
        let mut s = Scenario::new();
        let (old, layout, slot, previous, pinned, provider, requests) = {
            let screen = s.screen.borrow();
            let m = screen.mounted.as_ref().unwrap();
            (
                m.band.controls.details.clone(),
                m.deck.clone(),
                m.band_slot.clone(),
                m.band.toolbar.clone(),
                m.pinned_bar.action(PIN_APPLY).unwrap().clone(),
                screen.provider.clone().unwrap(),
                screen.details_intent.clone(),
            )
        };
        let old_node = s.tree.resolve_widget(&old).unwrap();
        s.click_handle(&old); // The real ordinary producer, before owner settlement.
        let queued = requests.borrow().as_ref().expect("actual Button queued its intent").anchor.clone();
        assert_eq!(requests.borrow().as_ref().unwrap().category, CommandCategory(0));
        assert_eq!(s.tree.resolve_widget(&queued), Ok(old_node));
        assert!(s.screen.borrow().group_details.is_none());

        // Same category deliberately defeats category-only qualification. Use
        // the existing checked band owner while preserving the original request.
        let recipe = s.screen.borrow().command_band(CommandCategory(0), &s.app.context.theme);
        let (toolbar, controls) = replace_single_child(&mut s.tree, &layout, &slot, &previous, recipe).unwrap();
        RecordsWorkspace::enroll_band(&mut s.tree, &mut s.app.context, &provider, &controls, CommandCategory(0), &requests);
        let successor = controls.details.clone();
        s.screen.borrow_mut().mounted.as_mut().unwrap().band = CommandBand { toolbar, controls };
        assert!(s.tree.resolve_widget(&old).is_err());
        assert!(
            s.tree.resolve_widget(&requests.borrow().as_ref().unwrap().anchor).is_err(),
            "queued producer must stay retired, never become the latest anchor"
        );
        s.settle();
        assert!(requests.borrow().is_none(), "stale original request consumed once");
        assert!(s.screen.borrow().group_details.is_none(), "same-category successor must not receive the old opening intent");
        assert_eq!(s.screen.borrow().command_category, CommandCategory(0));
        assert!(s.tree.resolve_widget(&pinned).is_ok());
        s.click_handle(&successor); // The newly enrolled real producer is live.
        assert_eq!(s.tree.resolve_widget(&requests.borrow().as_ref().unwrap().anchor), s.tree.resolve_widget(&successor));
        s.settle();
        assert_eq!(s.screen.borrow().group_details.as_ref().unwrap().handle.status(), PopoverStatus::Open);
        assert!(requests.borrow().is_none());
        assert!(s.tree.resolve_widget(&successor).is_ok());

        let mut other = Scenario::new();
        let (anchor, category) = {
            let screen = other.screen.borrow();
            let m = screen.mounted.as_ref().unwrap();
            (m.band.controls.details.clone(), m.category.clone())
        };
        other.click_handle(&anchor);
        assert!(other.screen.borrow().details_intent.borrow().is_some());
        other.click(other.tab_point(&category, TabId(1)));
        other.settle();
        assert_eq!(other.screen.borrow().command_category, CommandCategory(1));
        assert!(other.screen.borrow().details_intent.borrow().is_none());
        assert!(other.screen.borrow().group_details.is_none(), "old category opening is consumed without replacement fallback");
    }

    #[test]
    fn action_widget_delivery_retires_restored_gates_and_dropdown_sessions_records_workspace_split_targets() {
        let mut s = Scenario::new();
        let (primary, related) = {
            let screen = s.screen.borrow();
            let c = &screen.mounted.as_ref().unwrap().band.controls;
            (c.split_apply.clone(), c.related.clone())
        };
        let before = s.screen.borrow().records.clone();
        assert!(matches!(s.button_availability(&primary), ActionAvailability::Disabled(_)));
        s.click_handle(&related);
        s.settle();
        s.assert_related_open(&related);
        assert!(matches!(s.button_availability(&primary), ActionAvailability::Disabled(_)));
        assert_eq!(s.screen.borrow().records, before, "opening secondary runs neither target");
        assert!(s.screen.borrow().closed.is_empty());
        s.key(KeyCode::Down, crate::core::event::PhysicalKeyCode::ArrowDown);
        s.key(KeyCode::Enter, crate::core::event::PhysicalKeyCode::Enter);
        s.settle();
        assert_eq!(s.screen.borrow().closed, vec![before[0].clone()], "actual Related menu closes its exact subject once");
        assert_eq!(s.screen.borrow().records, vec![before[1].clone()]);
        assert_eq!(s.screen.borrow().active, Some(RecordId(2)));
        let reopen = s.named_button("Reopen");
        s.click_handle(&reopen);
        s.settle();
        assert!(s.screen.borrow().closed.is_empty());
        assert_eq!(s.screen.borrow().records, vec![before[1].clone(), before[0].clone()]);

        let previous = s.screen.borrow().records[0].committed.clone();
        let field = s.field(false);
        let delivered = s.type_text(&field, " Split primary λ");
        s.settle();
        assert_eq!(s.screen.borrow().records[0].draft, delivered);
        assert_eq!(s.screen.borrow().records[0].committed, previous);
        assert!(s.screen.borrow().records[0].dirty());
        assert_eq!(s.button_availability(&primary), ActionAvailability::Enabled);
        s.click_handle(&primary);
        s.settle();
        assert_eq!(s.screen.borrow().records[0].committed, delivered);
        assert!(!s.screen.borrow().records[0].dirty());
        assert_eq!(s.screen.borrow().records[1], before[0], "split Apply cannot mutate the other record");
        assert!(s.screen.borrow().closed.is_empty());
        assert!(matches!(s.button_availability(&primary), ActionAvailability::Disabled(_)));
        s.click_handle(&related);
        s.settle();
        s.assert_related_open(&related);
        assert!(s.screen.borrow().closed.is_empty(), "reopened secondary still has no implicit execution");
    }
}

const KEY: ActionKey<bool> = ActionKey::parameterized(
    ActionId(9150),
    ActionSchema {
        name:    "test.set-dark",
        version: 1,
    },
);
const DEFINITIONS: [ActionDefinition; 1] = [KEY.definition("test.set-dark", "Set dark", "Set application theme", "View")];

#[derive(Default)]
struct State {
    evaluations: Cell<usize>,
    mode:        Cell<u8>,
    subject:     Cell<u64>,
    default:     Cell<Option<bool>>,
}

impl State {
    fn claim(&self, request: &ActionRequest) -> ActionClaim {
        self.evaluations.set(self.evaluations.get() + 1);
        if KEY.arguments(request).is_none() {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        }
        let facts = match self.mode.get() {
            0 => return ActionClaim::Absent,
            1 => ActionFacts::enabled(),
            2 => ActionFacts::disabled(None),
            3 => {
                return ActionClaim::present(
                    ActionSubject::new(self.subject.get()),
                    ActionFacts {
                        availability: ActionAvailability::Hidden,
                        ..ActionFacts::enabled()
                    },
                );
            }
            _ => return ActionClaim::Rejected(ActionRefusal::AmbiguousSubject),
        };
        ActionClaim::present(ActionSubject::new(self.subject.get()), facts)
    }
}

struct Provider {
    id:    WidgetInternalId,
    state: Rc<State>,
}

impl WidgetDowncast for Provider {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Provider {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let size = constraints.constrain(Size::new(80.0, 30.0));
        LayoutResult::new(size, size)
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
    fn action_definitions(&self) -> &[ActionDefinition] {
        &DEFINITIONS
    }
    fn default_action_request(&self, _: ActionId) -> Option<ActionRequest> {
        self.state.default.get().map(|value| KEY.request(value))
    }
    fn evaluate_action(&self, request: &ActionRequest, _: Option<&ActionSubject>) -> ActionClaim {
        self.state.claim(request)
    }
}

struct OwnerScreen {
    host:  ScreenHost,
    state: Rc<State>,
}

impl Screen for OwnerScreen {
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        cx.mount_child(Box::new(crate::widgets::label::Label::new("Owner")));
        &mut self.host
    }
    fn action_definitions(&self) -> &[ActionDefinition] {
        &DEFINITIONS
    }
    fn default_action_request(&self, _: ActionId) -> Option<ActionRequest> {
        self.state.default.get().map(|value| KEY.request(value))
    }
    fn evaluate_action(&self, request: &ActionRequest, _: Option<&ActionSubject>) -> ActionClaim {
        self.state.claim(request)
    }
}

fn mounted() -> (AppRoot, WidgetTree, Rc<State>) {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let mut app = AppRoot::new(AppContext::new(Theme::light()), root);
    let state = Rc::new(State::default());
    state.mode.set(1);
    state.default.set(Some(false));
    app.push_screen(Box::new(OwnerScreen {
        host:  ScreenHost::new(),
        state: state.clone(),
    }));
    app.rebuild_active_view(&mut tree);
    (app, tree, state)
}

fn item(id: u32) -> MenuItem {
    MenuItem::ActionRow {
        id,
        label: "Command".into(),
        icon: None,
        shortcut: None,
        disabled: false,
        submenu: None,
    }
}

#[test]
fn action_publication_shares_qualified_facts_and_scopes_owner_invalidation() {
    let (mut app, mut tree, state) = mounted();
    let root = app.base_screen_node.unwrap();
    let owner = ActionProviderId(ActionOwner::Screen(app.screens.stack.last().unwrap().action_lifetime.clone()));
    let subject = ActionSubject::new(0u64);
    let contextual = ActionExposure::new(KEY.request(false), ActionTarget::contextual());
    let explicit = ActionExposure::new(KEY.request(false), ActionTarget::explicit(owner.clone(), subject));
    let button = tree.add_child(root, Box::new(Button::with_text("Command")), None, 0);
    app.context.bind_action_button(&mut tree, button, contextual.clone()).unwrap();
    let mut menu = MenuModel::new();
    menu.add_title("Commands", vec![item(1)]);
    menu.bind_action(1, explicit.clone()).unwrap();
    app.context.set_menu_model(menu);
    let handle = dropdown_menu_handle().0;
    let dropdown = tree.add_child(root, Box::new(DropdownMenu::new(handle.clone(), "Commands")), None, 0);
    app.context
        .set_action_dropdown_bindings(&mut tree, dropdown, vec![item(2)], vec![(2, explicit)])
        .unwrap();
    let other = Rc::new(State::default());
    other.mode.set(1);
    other.default.set(Some(false));
    let node = tree.add_child(
        root,
        Box::new(Provider {
            id:    WidgetInternalId::new(),
            state: other.clone(),
        }),
        None,
        0,
    );
    let other_button = tree.add_child(root, Box::new(Button::with_text("Other")), None, 0);
    let other_provider = tree.action_provider(node).unwrap();
    app.context
        .bind_action_button(&mut tree, other_button, ActionExposure::new(KEY.request(false), ActionTarget::current_subject(other_provider)))
        .unwrap();
    app.flush_pending_actions_all(&mut tree);
    assert_eq!(state.evaluations.get(), 1, "current and explicit equivalent subjects share their owner publication");
    assert_eq!(other.evaluations.get(), 1);
    app.capture_palette_actions(&tree);
    assert_eq!(state.evaluations.get(), 1, "chooser discovery reuses the same qualified facts");
    state.mode.set(2);
    app.context.invalidate_action_provider(&owner);
    app.publish_action_exposures(&mut tree);
    assert_eq!(state.evaluations.get(), 2);
    assert_eq!(other.evaluations.get(), 1, "unrelated explicit off-focus owner is not queried");
    assert!(!app.context.menu_model.as_ref().unwrap().item_state(1).unwrap().enabled);
    let epoch = app.context.semantic_actions.publication;
    app.publish_action_exposures(&mut tree);
    assert_eq!(app.context.semantic_actions.publication, epoch, "idle produces no publication");
    other.subject.set(3);
    tree.invalidate_action_provider(node);
    app.publish_action_exposures(&mut tree);
    assert_eq!(other.evaluations.get(), 2);
    assert_eq!(state.evaluations.get(), 2);
    handle.borrow_mut().show_actions(RectF::new(0.0, 0.0, 80.0, 30.0), vec![item(2)], &[2]);
    app.publish_action_exposures(&mut tree);
    let old = app.context.semantic_actions.dropdowns[0].rows[0].1.presentation.as_ref().unwrap().activation;
    handle.borrow_mut().dismiss();
    handle.borrow_mut().show_actions(RectF::new(0.0, 0.0, 80.0, 30.0), vec![item(2)], &[2]);
    app.publish_action_exposures(&mut tree);
    assert_ne!(old, app.context.semantic_actions.dropdowns[0].rows[0].1.presentation.as_ref().unwrap().activation);
}

fn app_operation() -> AppAction<bool> {
    AppAction {
        key:        KEY,
        definition: DEFINITIONS[0],
        default:    |_| Some(true),
        evaluate:   |app, desired, _| {
            let mut facts = if app.theme.is_dark() == *desired { ActionFacts::disabled(None) } else { ActionFacts::enabled() };
            facts.mark = if app.theme.is_dark() { ActionMark::On } else { ActionMark::Off };
            ActionClaim::present(ActionSubject::unit(), facts)
        },
        execute:    |app, desired, _| {
            app.set_theme(if *desired { Theme::dark() } else { Theme::light() });
            app.invalidate_app_actions();
            ActionOutcome::Handled
        },
    }
}

fn register_app(app: &mut AppRoot) {
    app.context.registry.register_app_action(app_operation()).unwrap();
}

#[test]
fn typed_button_binding_checks_live_mount_and_phase() {
    use crate::core::rect_authority::PaintAuthorityGuard;

    let (mut app, mut tree, state) = mounted();
    register_app(&mut app);
    state.mode.set(0);
    let root = app.base_screen_node.unwrap();
    let button = tree.add_child(root, Box::new(Button::with_text("Theme")), None, 0);
    let (foreign_app, mut foreign_tree, _) = mounted();
    let foreign_button = foreign_tree.add_child(foreign_app.base_screen_node.unwrap(), Box::new(Button::with_text("Other")), None, 0);
    assert_eq!(foreign_button, button);
    let foreign = foreign_tree.widget_handle(foreign_button).unwrap();
    let exposure = ActionExposure::new(KEY.request(true), ActionTarget::current_subject(app.context.app_action_provider()));

    {
        let _paint = PaintAuthorityGuard::enter();
        assert_eq!(
            app.context.bind_action_button_handle(&mut tree, &foreign, exposure.clone()),
            Err(ActionBindingError::Access(WidgetAccessError::WrongPhase))
        );
    }
    assert_eq!(app.context.bind_action_button_handle(&mut tree, &foreign, exposure.clone()), Err(ActionBindingError::Access(WidgetAccessError::WrongTree)));
    assert!(app.context.semantic_actions.discrete_presentations.is_empty());

    let handle = tree.widget_handle(button).unwrap();
    app.context.bind_action_button_handle(&mut tree, &handle, exposure.clone()).unwrap();
    app.publish_action_exposures(&mut tree);
    let owner = tree.widget_id_for_node(button).unwrap();
    let original_mount = tree.concrete_mount(owner).unwrap();
    let [binding] = app.context.semantic_actions.discrete_presentations.as_slice() else {
        panic!("expected one managed Button")
    };
    assert_eq!(binding.mount, original_mount);
    assert_eq!(binding.exposure, exposure);
    assert!(binding.live.presentation.is_some());

    let ordinary = tree.add_child(root, Box::new(Button::with_text("Callback").on_click(|| {})), None, 0);
    let ordinary = tree.widget_handle(ordinary).unwrap();
    assert_eq!(app.context.bind_action_button_handle(&mut tree, &ordinary, exposure.clone()), Err(ActionBindingError::Refused(ActionRefusal::InvalidRequest)));
    assert!(tree.read_widget(&ordinary, |button| button.on_click.is_some()).unwrap());

    tree.replace_widget_only(button, Box::new(Button::with_text("Replacement")));
    let replacement_mount = tree.concrete_mount(owner).unwrap();
    assert_ne!(replacement_mount, original_mount);
    assert_eq!(app.context.bind_action_button_handle(&mut tree, &handle, exposure.clone()), Err(ActionBindingError::Access(WidgetAccessError::RetiredMount)));
    let [binding] = app.context.semantic_actions.discrete_presentations.as_slice() else {
        panic!("expected only the original binding")
    };
    assert_eq!(binding.mount, original_mount);

    let replacement = tree.widget_handle(button).unwrap();
    app.context.bind_action_button_handle(&mut tree, &replacement, exposure).unwrap();
    app.publish_action_exposures(&mut tree);
    let [binding] = app.context.semantic_actions.discrete_presentations.as_slice() else {
        panic!("expected one replacement binding")
    };
    assert_eq!(binding.mount, replacement_mount);
    assert!(binding.live.presentation.is_some());
}

#[test]
fn typed_dropdown_binding_preserves_managed_rows_and_checks_mount() {
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            event::{FusedInputEvent, KeyCode, Modifiers, PhysicalKeyCode},
            event_router::EventRouter,
            icon::IconRegistry,
            rect_authority::PaintAuthorityGuard,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::binding_registry::BindingRegistry,
    };

    let (mut app, mut tree, state) = mounted();
    register_app(&mut app);
    state.mode.set(0);
    let root = app.active_input_root_node();
    let (menu, _) = dropdown_menu_handle();
    let node = tree.add_child(app.base_screen_node.unwrap(), Box::new(DropdownMenu::new(menu.clone(), "Theme")), None, 1);
    let handle = tree.widget_handle(node).unwrap();
    let (foreign_app, mut foreign_tree, _) = mounted();
    let (foreign_menu, _) = dropdown_menu_handle();
    let foreign_node = foreign_tree.add_child(foreign_app.base_screen_node.unwrap(), Box::new(DropdownMenu::new(foreign_menu, "Other")), None, 1);
    assert_eq!(foreign_node, node);
    let foreign = foreign_tree.widget_handle(foreign_node).unwrap();
    let exposure = ActionExposure::new(KEY.request(true), ActionTarget::current_subject(app.context.app_action_provider()));

    {
        let _paint = PaintAuthorityGuard::enter();
        let wrong_phase = Err(ActionBindingError::Access(WidgetAccessError::WrongPhase));
        assert_eq!(app.context.enroll_action_dropdown_handle(&tree, &foreign), wrong_phase);
        assert_eq!(
            app.context
                .set_action_dropdown_bindings_handle(&mut tree, &foreign, vec![item(2)], vec![(3, exposure.clone())]),
            wrong_phase
        );
    }
    let wrong_tree = Err(ActionBindingError::Access(WidgetAccessError::WrongTree));
    assert_eq!(app.context.enroll_action_dropdown_handle(&tree, &foreign), wrong_tree);
    assert_eq!(
        app.context
            .set_action_dropdown_bindings_handle(&mut tree, &foreign, vec![item(2)], vec![(2, exposure.clone())]),
        wrong_tree
    );
    assert!(app.context.semantic_actions.dropdowns.is_empty());

    app.context.enroll_action_dropdown_handle(&tree, &handle).unwrap();
    let owner = tree.widget_id_for_node(node).unwrap();
    let original_mount = tree.concrete_mount(owner).unwrap();
    let [enrollment] = app.context.semantic_actions.dropdowns.as_slice() else {
        panic!("expected one enrolled menu")
    };
    assert_eq!(enrollment.mount, original_mount);
    assert!(enrollment.bindings.is_empty());
    app.context
        .set_action_dropdown_bindings_handle(&mut tree, &handle, vec![item(1)], vec![(1, exposure.clone())])
        .unwrap();

    let mut scene = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let theme = Theme::light();
    let icons = IconRegistry::new(&[]);
    let mut open_menu = |tree: &mut WidgetTree| {
        scene.frame(tree, root, Constraints::tight(Size::new(280.0, 180.0)), &theme, &mut text, &icons);
        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::with_ui_interaction_policy(UiInteractionPolicy::NavigationAndCapture);
        router.request_focus_for_widget(tree, owner, &mut domain);
        router.route_input_event(
            tree,
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         web_time::Instant::now(),
                key_code:     KeyCode::Enter,
                physical_key: PhysicalKeyCode::Enter,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
            Some(root),
            &mut text,
            None,
            &mut domain,
            &mut BindingRegistry::new(),
        );
        assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Capture);
    };
    open_menu(&mut tree);
    app.publish_action_exposures(&mut tree);
    let projection = {
        let menu = menu.borrow();
        assert!(menu.is_open());
        assert!(matches!(menu.surface().items(), [MenuItem::ActionRow { id: 1, disabled: false, .. }]));
        (menu.surface().session(), menu.surface().projection_revision())
    };
    let [(row, live)] = app.context.semantic_actions.dropdowns[0].rows.as_slice() else {
        panic!("expected one projected row")
    };
    assert_eq!(*row, 1);
    assert!(live.presentation.is_some());

    assert_eq!(
        app.context
            .set_action_dropdown_bindings_handle(&mut tree, &handle, vec![item(2)], vec![(3, exposure.clone())]),
        Err(ActionBindingError::Refused(ActionRefusal::InvalidRequest))
    );
    assert_eq!(
        app.context
            .set_action_dropdown_bindings_handle(&mut tree, &foreign, vec![item(2)], vec![(2, exposure.clone())]),
        wrong_tree
    );
    assert!(!app.context.semantic_actions.dirty);
    assert_eq!(app.context.semantic_actions.dropdowns[0].bindings, [(1, exposure.clone())]);
    {
        let menu = menu.borrow();
        assert!(menu.is_open());
        assert_eq!((menu.surface().session(), menu.surface().projection_revision()), projection);
        assert!(matches!(menu.surface().items(), [MenuItem::ActionRow { id: 1, disabled: false, .. }]));
    }

    let (replacement_menu, _) = dropdown_menu_handle();
    let mut replacement = DropdownMenu::new(replacement_menu.clone(), "Replacement");
    replacement.set_actions(vec![item(4)]);
    tree.replace_widget_only(node, Box::new(replacement));
    assert_ne!(tree.concrete_mount(owner).unwrap(), original_mount);
    let retired = Err(ActionBindingError::Access(WidgetAccessError::RetiredMount));
    assert_eq!(app.context.enroll_action_dropdown_handle(&tree, &handle), retired);
    assert_eq!(
        app.context
            .set_action_dropdown_bindings_handle(&mut tree, &handle, vec![item(2)], vec![(2, exposure)]),
        retired
    );
    let [enrollment] = app.context.semantic_actions.dropdowns.as_slice() else {
        panic!("expected only the original menu enrollment")
    };
    assert_eq!(enrollment.mount, original_mount);
    open_menu(&mut tree);
    let menu = replacement_menu.borrow();
    assert!(menu.is_open());
    assert!(matches!(menu.surface().items(), [MenuItem::ActionRow { id: 4, disabled: false, .. }]));
}

#[test]
fn action_provider_defaults_are_resolved_with_each_claim_and_typed_app_execution() {
    let (mut app, mut tree, state) = mounted();
    register_app(&mut app);
    let revision = app.context.registry.definition_revision();
    register_app(&mut app);
    assert_eq!(app.context.registry.definition_revision(), revision, "compatible app discovery is idempotent");
    let mut invalid = app_operation();
    invalid.key = ActionKey::parameterized(
        ActionId(9152),
        ActionSchema {
            name:    "test.set-dark",
            version: 1,
        },
    );
    assert_eq!(app.context.registry.register_app_action(invalid), Err(ActionRefusal::InvalidRequest));
    assert_eq!(app.context.registry.definition_revision(), revision);
    state.mode.set(0);
    let selected = app.resolve_default_action(&tree, KEY.id(), false, &app.action_scope()).unwrap();
    assert_eq!(KEY.arguments(&selected.action.request), Some(&true), "Absent selects the app's own default");
    assert_eq!(selected.facts.mark, ActionMark::Off);
    assert_eq!(app.execute_qualified_action(&mut tree, selected.action, None), ActionOutcome::Handled);
    assert!(app.context.theme.is_dark());
    let app_target = ActionTarget::current_subject(app.context.app_action_provider());
    assert_eq!(
        app.invoke_action(&mut tree, ActionExposure::new(KEY.request(true), app_target.clone())),
        ActionOutcome::Rejected(ActionRefusal::Disabled(None))
    );
    assert_eq!(app.invoke_action(&mut tree, ActionExposure::new(KEY.request(false), app_target)), ActionOutcome::Handled);
    assert!(!app.context.theme.is_dark(), "explicit bool is not replaced by the app default");
    for (mode, expected) in [
        (2, ActionRefusal::Disabled(None)),
        (3, ActionRefusal::Hidden),
        (4, ActionRefusal::AmbiguousSubject),
    ] {
        state.mode.set(mode);
        let candidate = app.resolve_default_action(&tree, KEY.id(), false, &app.action_scope());
        assert_eq!(candidate.and_then(Candidate::admit).unwrap_err(), expected);
        assert!(!app.context.theme.is_dark(), "higher refusal cannot execute the app operation");
    }
    state.mode.set(0);
    state.default.set(None);
    assert_eq!(app.resolve_default_action(&tree, KEY.id(), false, &app.action_scope()).err(), Some(ActionRefusal::InvalidRequest));
}

#[test]
fn action_menu_runtime_rebind_and_installed_gate_survive_final_settlement() {
    let (mut app, mut tree, state) = mounted();
    register_app(&mut app);
    state.mode.set(0);
    let exposure = |value| ActionExposure::new(KEY.request(value), ActionTarget::current_subject(app.context.app_action_provider()));
    let on = exposure(true);
    let off = exposure(false);
    let mut menu = MenuModel::new();
    menu.add_title("Commands", vec![item(1)]);
    menu.bind_action(1, ActionExposure::new(KEY.request(true), ActionTarget::contextual())).unwrap();
    app.context.set_menu_model(menu);
    app.flush_pending_actions_all(&mut tree);
    let before_equivalent = app.context.menu_model.as_ref().unwrap().activation_for(1).unwrap();
    app.context.queue_menu_action(before_equivalent);
    app.context.menu_model_mut().unwrap().bind_action(1, on.clone()).unwrap();
    app.flush_pending_actions_all(&mut tree);
    let model = app.context.menu_model.as_ref().unwrap();
    assert!(model.managed_projection(1).is_some(), "equivalent target-policy rebind restores the actual installed projection");
    assert!(!model.admits_activation(before_equivalent));
    assert!(!app.context.theme.is_dark(), "the prior installed activation stays retired");
    let after_equivalent = model.activation_for(1).unwrap();
    assert_ne!(before_equivalent, after_equivalent);
    app.context.queue_menu_action(after_equivalent);
    app.flush_pending_actions_all(&mut tree);
    assert!(app.context.theme.is_dark(), "fresh equivalent binding executes without a focus change");
    app.context.set_theme(Theme::light());
    app.context.invalidate_app_actions();
    app.flush_pending_actions_all(&mut tree);
    let old = app.context.menu_model.as_ref().unwrap().activation_for(1).unwrap();
    app.context.queue_menu_action(old);
    app.context.menu_model_mut().unwrap().bind_action(1, off).unwrap();
    app.flush_pending_actions_all(&mut tree);
    assert!(!app.context.theme.is_dark());
    assert!(app.context.menu_model.as_ref().unwrap().managed_projection(1).is_some(), "runtime rebind publishes without focus change");
    app.context.menu_model_mut().unwrap().bind_action(1, on).unwrap();
    app.flush_pending_actions_all(&mut tree);
    let fresh = app.context.menu_model.as_ref().unwrap().activation_for(1).unwrap();
    app.context.queue_menu_action(fresh);
    app.context.menu_model_mut().unwrap().set_enabled(1, false);
    app.context.menu_model_mut().unwrap().set_enabled(1, true);
    app.flush_pending_actions_all(&mut tree);
    assert!(!app.context.theme.is_dark(), "a restored gate does not revive its installed activation");
    let fresh = app.context.menu_model.as_ref().unwrap().activation_for(1).unwrap();
    app.context.queue_menu_action(fresh);
    app.flush_pending_actions_all(&mut tree);
    assert!(app.context.theme.is_dark(), "a fresh lawful activation executes");

    app.context.set_theme(Theme::light());
    app.context.invalidate_app_actions();
    let gate = ActionId(9151);
    app.context.registry.add(Action {
        id:          gate,
        name:        "close local gate",
        description: "close local gate",
        category:    "Test",
        shortcut:    None,
        scope:       ActionScope::Global,
        handler:     |app| app.menu_model_mut().unwrap().set_enabled(1, false),
    });
    let registry = &app.context.registry;
    let mut menu = MenuModel::new();
    menu.add_title("Commands", vec![item(1), item(2)]);
    menu.bind_action(1, ActionExposure::new(KEY.request(true), ActionTarget::current_subject(app.context.app_action_provider())))
        .unwrap();
    menu.bind(2, gate, registry);
    app.context.set_menu_model(menu);
    app.flush_pending_actions_all(&mut tree);
    let model = app.context.menu_model.as_ref().unwrap();
    let first = model.activation_for(2).unwrap();
    let second = model.activation_for(1).unwrap();
    app.context.queue_menu_action(first);
    app.context.queue_menu_action(second);
    app.flush_pending_actions_all(&mut tree);
    assert!(!app.context.theme.is_dark(), "the earlier handoff's local gate change refuses the queued installed item");
}

#[test]
fn action_widget_delivery_retires_restored_gates_and_dropdown_sessions() {
    let (mut app, mut tree, state) = mounted();
    register_app(&mut app);
    state.mode.set(0);
    let root = app.base_screen_node.unwrap();
    let exposure = ActionExposure::new(KEY.request(true), ActionTarget::current_subject(app.context.app_action_provider()));
    let button = tree.add_child(root, Box::new(Button::with_text("Theme")), None, 0);
    app.context.bind_action_button(&mut tree, button, exposure.clone()).unwrap();
    let (handle, _) = dropdown_menu_handle();
    let dropdown = tree.add_child(root, Box::new(DropdownMenu::new(handle.clone(), "Theme")), None, 0);
    app.context
        .set_action_dropdown_bindings(&mut tree, dropdown, vec![item(1)], vec![(1, exposure)])
        .unwrap();
    app.flush_pending_actions_all(&mut tree);
    let token = app.context.semantic_actions.discrete_presentations[0]
        .live
        .presentation
        .as_ref()
        .unwrap()
        .activation;
    let owner = tree.widget_id_for_node(button).unwrap();
    tree.push_action_activation(owner, token, None);
    let widget = tree.node_mut(button).unwrap().widget.as_mut();
    use crate::core::widget_availability::{EffectiveWidgetAvailability, publish};
    publish(
        widget,
        EffectiveWidgetAvailability {
            enabled:   false,
            read_only: None,
        },
    );
    publish(
        widget,
        EffectiveWidgetAvailability {
            enabled:   true,
            read_only: None,
        },
    );
    app.flush_pending_actions_all(&mut tree);
    assert!(!app.context.theme.is_dark(), "local availability restoration cannot revive queued Button delivery");
    tree.push_action_activation(owner, token, None);
    app.flush_pending_actions_all(&mut tree);
    assert!(app.context.theme.is_dark());
    app.context.set_theme(Theme::light());
    app.context.invalidate_app_actions();
    handle.borrow_mut().show_actions(RectF::new(0.0, 0.0, 80.0, 30.0), vec![item(1)], &[1]);
    app.publish_action_exposures(&mut tree);
    let session = handle.borrow().surface().session();
    handle.borrow_mut().surface_mut().select_id(1);
    let old = handle.borrow_mut().surface_mut().take_action_activation().unwrap();
    let owner = tree.widget_id_for_node(dropdown).unwrap();
    tree.push_action_activation(owner, old, Some(session));
    handle.borrow_mut().show_actions(RectF::new(0.0, 0.0, 80.0, 30.0), vec![item(1)], &[1]);
    app.flush_pending_actions_all(&mut tree);
    assert!(!app.context.theme.is_dark(), "a new menu session cannot accept its predecessor's row delivery");
    let session = handle.borrow().surface().session();
    handle.borrow_mut().surface_mut().select_id(1);
    let fresh = handle.borrow_mut().surface_mut().take_action_activation().unwrap();
    tree.push_action_activation(owner, fresh, Some(session));
    app.flush_pending_actions_all(&mut tree);
    assert!(app.context.theme.is_dark(), "a distinct fresh row selection executes once");
}

#[test]
fn action_confirmation_retires_with_its_actual_dialog_on_the_same_screen() {
    use crate::{core::event_router::EventRouter, platform::font_manager_text_engine::FontManagerTextEngine};
    let (mut app, mut tree, _) = mounted();
    let action = app.resolve_default_action(&tree, KEY.id(), false, &app.action_scope()).unwrap().action;
    let token = ActionContinuation(999);
    app.context.semantic_actions.confirmations.insert(token, Confirmation { action, dialog: None });
    app.open_modal(Box::new(OwnerScreen {
        host:  ScreenHost::new(),
        state: Rc::new(State::default()),
    }));
    app.rebuild_active_view(&mut tree);
    let mut router = EventRouter::new();
    let mut domain = InteractionDomainState::new();
    let mut text = FontManagerTextEngine::new_with_system_ui();
    app.process_nav_queue_with_actions(&mut tree, &mut router, &mut domain, &mut text);
    assert!(app.context.semantic_actions.confirmations[&token].dialog.is_some());
    assert!(app.close_modal());
    app.process_nav_queue_with_actions(&mut tree, &mut router, &mut domain, &mut text);
    assert!(app.context.semantic_actions.confirmations.is_empty(), "dialog destruction retires its confirmation without replacing the screen");
}

#[test]
fn screen_action_registration_diagnoses_refusals() {
    use std::{
        fmt,
        sync::{Arc, Mutex},
    };
    use tracing::{
        Event, Subscriber,
        field::{Field, Visit},
    };
    use tracing_subscriber::{Layer, layer::Context, prelude::*};

    #[derive(Default)]
    struct Fields {
        id:       Option<u64>,
        name:     Option<String>,
        provider: Option<String>,
        reason:   Option<String>,
        message:  Option<String>,
    }
    impl Visit for Fields {
        fn record_u64(&mut self, field: &Field, value: u64) {
            if field.name() == "id" {
                self.id = Some(value);
            }
        }
        fn record_str(&mut self, field: &Field, value: &str) {
            match field.name() {
                "name" => self.name = Some(value.into()),
                "provider" => self.provider = Some(value.into()),
                "message" => self.message = Some(value.into()),
                _ => {}
            }
        }
        fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
            match field.name() {
                "reason" => self.reason = Some(format!("{value:?}")),
                "message" => self.message = Some(format!("{value:?}")),
                _ => {}
            }
        }
    }
    struct Capture(Arc<Mutex<Vec<(tracing::Level, Fields)>>>);
    impl<S: Subscriber> Layer<S> for Capture {
        fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
            if event.metadata().target() != module_path!().trim_end_matches("::tests") {
                return;
            }
            let mut fields = Fields::default();
            event.record(&mut fields);
            if fields.message.as_deref() == Some("action definition rejected at Screen registration") {
                self.0.lock().unwrap().push((*event.metadata().level(), fields));
            }
        }
    }

    struct Declarations(&'static [ActionDefinition]);
    impl Screen for Declarations {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            cx.mount_child(Box::new(crate::widgets::label::Label::new("Declarations")));
        }
        fn action_definitions(&self) -> &[ActionDefinition] {
            self.0
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }
    const RESERVED_KEY: ActionKey<bool> = ActionKey::parameterized(
        ActionId::FOCUS_NEXT,
        ActionSchema {
            name:    "test.reserved-screen",
            version: 1,
        },
    );
    const RESERVED: ActionDefinition = RESERVED_KEY.definition("test.reserved-screen", "Reserved", "Reserved ID attempt", "Test");
    const CONFLICT: ActionDefinition = KEY.definition("test.incompatible-screen", "Conflict", "Incompatible definition attempt", "Test");
    const AFTER_KEY: ActionKey<bool> = ActionKey::parameterized(
        ActionId(9153),
        ActionSchema {
            name:    "test.after-refusal",
            version: 1,
        },
    );
    const AFTER: ActionDefinition = AFTER_KEY.definition("test.after-refusal", "After refusal", "Valid subsequent definition", "Test");
    const BASE: [ActionDefinition; 2] = [RESERVED, DEFINITIONS[0]];
    const MODAL: [ActionDefinition; 3] = [DEFINITIONS[0], CONFLICT, AFTER];

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let mut app = AppRoot::new(AppContext::new(Theme::light()), root);
    let revision = app.context.registry.definition_revision();
    let reserved_before = app
        .context
        .registry
        .definition(RESERVED_KEY.id())
        .copied()
        .expect("existing engine action metadata");
    assert!(reserved_before != RESERVED);
    let events = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry().with(Capture(Arc::clone(&events)));
    tracing::subscriber::with_default(subscriber, || {
        app.push_screen(Box::new(Declarations(&BASE)));
        app.open_modal(Box::new(Declarations(&MODAL)));
        app.rebuild_active_view(&mut tree);
    });

    let events = events.lock().unwrap();
    let observed: Vec<_> = events
        .iter()
        .map(|(level, fields)| (*level, fields.id, fields.name.as_deref(), fields.provider.as_deref(), fields.reason.as_deref()))
        .collect();
    assert_eq!(
        observed,
        [
            (tracing::Level::WARN, Some(RESERVED_KEY.id().0), Some(RESERVED.name), Some("base"), Some("InvalidRequest")),
            (tracing::Level::WARN, Some(KEY.id().0), Some(CONFLICT.name), Some("modal"), Some("InvalidRequest")),
        ]
    );
    assert!(app.context.registry.definition(KEY.id()) == Some(&DEFINITIONS[0]), "incompatible modal declaration must not replace the base definition");
    assert!(app.context.registry.definition(AFTER_KEY.id()) == Some(&AFTER), "registration continues after refusal");
    assert!(app.context.registry.definition(RESERVED_KEY.id()) == Some(&reserved_before), "reserved engine metadata stays unchanged");
    assert_eq!(app.context.registry.definition_revision(), revision + 2, "only the two new accepted declarations advance the registry");
}

#[test]
fn screen_action_reveal_activates_mounted_modal() {
    const LOWER_KEY: ActionKey<()> = ActionKey::unit(ActionId(9154));
    const LOWER_DEFINITIONS: [ActionDefinition; 1] = [LOWER_KEY.definition("test.lower-modal", "Lower command", "Run the lower modal's command", "Test")];

    struct LowerModal(Rc<Cell<usize>>);
    impl Screen for LowerModal {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            cx.mount_child(Box::new(crate::widgets::label::Label::new("Lower modal")));
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
        fn action_definitions(&self) -> &[ActionDefinition] {
            &LOWER_DEFINITIONS
        }
        fn evaluate_action(&self, request: &ActionRequest, _: Option<&ActionSubject>) -> ActionClaim {
            if LOWER_KEY.arguments(request).is_some() {
                ActionClaim::present(ActionSubject::unit(), ActionFacts::enabled())
            } else {
                ActionClaim::Absent
            }
        }
        fn execute_action(&mut self, _: &mut ScreenContext<'_>, request: &ActionRequest, _: &ActionSubject) -> ActionOutcome {
            if LOWER_KEY.arguments(request).is_none() {
                return ActionOutcome::Rejected(ActionRefusal::InvalidRequest);
            }
            self.0.set(self.0.get() + 1);
            ActionOutcome::Handled
        }
    }

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let mut app = AppRoot::new(AppContext::new(Theme::light()), root);
    let executions = Rc::new(Cell::new(0));
    app.open_modal(Box::new(LowerModal(executions.clone())));
    app.open_modal(Box::new(OwnerScreen {
        host:  ScreenHost::new(),
        state: Rc::new(State::default()),
    }));
    app.rebuild_active_view(&mut tree);

    let [lower, upper] = app.modals.stack.as_slice() else {
        panic!("expected two retained modals")
    };
    let lower_root = lower.mounted_node.expect("covered lower modal is mounted");
    let upper_root = upper.mounted_node.expect("upper modal is mounted");
    let lower_lifetime = lower.action_lifetime.clone();
    let lower_owner = tree.widget_id_for_node(lower_root).unwrap();
    let lower_mount = tree.concrete_mount(lower_owner).expect("live lower mount");
    assert_eq!(app.active_input_root_node(), upper_root);
    assert!(app.context.registry.definition(KEY.id()) == Some(&DEFINITIONS[0]));
    assert!(app.context.registry.definition(LOWER_KEY.id()).is_none());

    let command = ActionExposure::new(LOWER_KEY.request(()), ActionTarget::contextual());
    assert_eq!(app.invoke_action(&mut tree, command.clone()), ActionOutcome::Rejected(ActionRefusal::Absent));
    assert_eq!(executions.get(), 0, "the covered lower command cannot run");

    assert!(app.close_modal());
    assert_eq!(app.invoke_action(&mut tree, command), ActionOutcome::Handled, "the revealed modal handles its first command without rebuilding");
    assert_eq!(executions.get(), 1);

    let assert_lower_retained = |app: &AppRoot, tree: &WidgetTree| {
        let entry = app.modals.top_entry().expect("revealed lower modal");
        assert_eq!(app.active_input_root_node(), lower_root);
        assert_eq!(entry.mounted_node, Some(lower_root));
        assert_eq!(entry.action_lifetime, lower_lifetime);
        assert_eq!(tree.concrete_mount(lower_owner).as_ref(), Some(&lower_mount));
    };
    assert_lower_retained(&app, &tree);

    app.rebuild_active_view(&mut tree);
    assert_lower_retained(&app, &tree);
    assert!(tree.node(upper_root).is_none(), "the closed upper mount is retired by the ordinary traversal");
}

#[test]
fn command_combo_window_popup_profiles_modal_band_and_retirement() {
    use crate::{
        core::{
            app::{RetainedSceneTestHarness, app_root_overlay_input_tests::dispatch_physical_raw},
            composition::{flex, widget},
            event::{InteractionDomains, PointerButton, PointerDevice, RawButtonState, RawInputEvent, WindowId},
            input_fusion::InputFusion,
            layout::{Alignment, FlexParams},
            paint::{Color, ColorStop, FrostedGlassAppearance, GradientDef, ModalPaintBand, SurfaceGradient},
            popup::{PopupInteractionPolicy, PopupWidthPolicy},
            scene::SceneNode,
        },
        model::tabular::column::ColumnId,
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::{combo_box::ComboBox, flex::Flex, label::Label},
    };
    use std::{cell::Cell, time::Instant};
    let make = || {
        let mut combo = ComboBox::simple(vec!["Summary".into(), "Full".into()]);
        combo.set_text_input_enabled(false);
        combo
    };
    let mut profiles = WidgetTree::new();
    let consumer = profiles.create_root(Box::new(Flex::column()), None, 0);
    let mut ordinary = make();
    ordinary.open_popup();
    let editor = profiles.add_child(consumer, Box::new(ordinary), None, 0);
    assert!(crate::core::app::window_popup_visible(profiles.node(editor).unwrap()));
    assert!(
        !crate::core::app::date_time_window_popup_open(profiles.node(editor).unwrap().widget.as_ref()),
        "a visible ComboBox is not an active stock-picker owner"
    );
    assert_eq!(profiles.qualify_cell_editor(consumer, editor, 1, ColumnId::new()), Ok(true));
    assert!(!crate::core::app::window_popup_visible(profiles.node(editor).unwrap()), "the existing explicit integrated profile is excluded");
    let color = Color::from_hex(0x303234);
    let face = SurfaceGradient::new(GradientDef {
        kind:  crate::core::paint::GradientKind::Linear,
        p0:    (0.0, 0.0),
        p1:    (0.0, 1.0),
        stops: vec![ColorStop { offset: 0.0, color }, ColorStop { offset: 1.0, color }],
    })
    .unwrap();
    let appearance = crate::core::appearance::InputSurfaceAppearance::try_new(face, color, color, color, color, color, 3.0).unwrap();
    let mut glass = make()
        .with_interaction_policy(PopupInteractionPolicy {
            width: PopupWidthPolicy::MatchTrigger,
        })
        .with_input_surface_appearance(appearance)
        .try_with_frosted_glass(FrostedGlassAppearance::try_new(4.0, color, 0.8).unwrap())
        .unwrap();
    glass.open_popup();
    let frosted = profiles.add_child(consumer, Box::new(glass), None, 0);
    assert!(!crate::core::app::window_popup_visible(profiles.node(frosted).unwrap()), "the genuine checked frosted profile retains its joined path");

    struct PopupScreen {
        combo:   Rc<Cell<Option<NodeId>>>,
        commits: Rc<Cell<usize>>,
        popup:   bool,
    }
    impl Screen for PopupScreen {
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            if self.popup {
                let mut combo = ComboBox::simple(vec!["Modal Summary".into(), "Modal Full".into()]);
                combo.set_text_input_enabled(false);
                let commits = self.commits.clone();
                combo.set_on_committed(move |_| commits.set(commits.get() + 1));
                cx.mount(flex(
                    Flex::column().with_align_items(Alignment::Stretch),
                    (widget(combo).with_flex(FlexParams::fixed(28.0)), widget(Label::new("Actual modal popup owner"))),
                ))
                .unwrap();
                self.combo.set(
                    cx.tree
                        .children(cx.parent_node)
                        .into_iter()
                        .flat_map(|node| cx.tree.children(node))
                        .find(|node| cx.tree.node(*node).unwrap().widget.as_any().is::<ComboBox>()),
                );
                assert!(self.combo.get().is_some());
            } else {
                cx.mount_child(Box::new(Label::new("Actual upper modal")));
            }
        }
    }
    fn bands(nodes: &[SceneNode], inherited: Option<ModalPaintBand>, out: &mut Vec<ModalPaintBand>) {
        for node in nodes {
            match node {
                SceneNode::RetainedFragment(n) => bands(&n.children, n.modal_band.or(inherited), out),
                SceneNode::Clip(n) => bands(&n.children, inherited, out),
                SceneNode::Scroll(n) => bands(&n.children, inherited, out),
                SceneNode::Layer(n) => bands(&n.children, inherited, out),
                SceneNode::Text(t) if t.text == "Modal Full" => out.push(inherited.unwrap()),
                _ => {}
            }
        }
    }
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let theme = Theme::light();
    let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
    let combo = Rc::new(Cell::new(None));
    let commits = Rc::new(Cell::new(0));
    app.open_modal(Box::new(PopupScreen {
        combo:   combo.clone(),
        commits: commits.clone(),
        popup:   true,
    }));
    app.rebuild_active_view(&mut tree);
    let mut frames = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let icons = crate::core::icon::IconRegistry::new(&[]);
    let mut domains = InteractionDomains::new();
    let mut router = crate::core::event_router::EventRouter::new();
    let mut fusion = InputFusion::new();
    let constraints = Constraints::tight(Size::new(480.0, 360.0));
    frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
    let node = combo.get().unwrap();
    let owner = tree.node(node).unwrap().id;
    let mount = tree.concrete_mount(owner).unwrap();
    let trigger = tree.get_absolute_paint_rect(node).unwrap();
    let click = |app: &mut AppRoot,
                 tree: &mut WidgetTree,
                 router: &mut crate::core::event_router::EventRouter,
                 domains: &mut InteractionDomains,
                 fusion: &mut InputFusion,
                 text: &mut FontManagerTextEngine,
                 position| {
        for state in [RawButtonState::Pressed, RawButtonState::Released] {
            dispatch_physical_raw(
                app,
                tree,
                router,
                domains.primary_state_mut(),
                fusion,
                text,
                RawInputEvent::PointerButton {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                    state,
                    position,
                },
            );
        }
    };
    click(&mut app, &mut tree, &mut router, &mut domains, &mut fusion, &mut text, trigger.center());
    frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
    frames.advance_transition_time(0.025);
    let opened = frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
    let mut actual_bands = Vec::new();
    bands(&opened.scene_root, None, &mut actual_bands);
    assert_eq!(actual_bands, [ModalPaintBand::Modal(0)]);
    let popup = tree.combo_popup_input_geometry(owner).unwrap();
    let target = crate::core::math::Point::new(trigger.x + popup.rows.x + 20.0, trigger.y + popup.rows.y + 36.0);
    app.open_modal(Box::new(PopupScreen {
        combo:   Rc::new(Cell::new(None)),
        commits: commits.clone(),
        popup:   false,
    }));
    app.rebuild_active_view(&mut tree);
    frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
    assert_ne!(
        tree.hit_test_for_routing_in_root(target.x, target.y, Some(app.active_input_root_node()))
            .map(|(hit, _)| hit.widget_id),
        Some(owner)
    );
    click(&mut app, &mut tree, &mut router, &mut domains, &mut fusion, &mut text, target);
    assert_eq!(commits.get(), 0, "the covered modal popup never receives the upper modal's press");
    assert!(app.close_modal() && app.close_modal());
    app.rebuild_active_view(&mut tree);
    let retired = frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
    assert!(!mount.is_live() && tree.combo_popup_input_geometry(owner).is_none());
    let mut retired_bands = Vec::new();
    bands(&retired.scene_root, None, &mut retired_bands);
    assert!(retired_bands.is_empty());
}
