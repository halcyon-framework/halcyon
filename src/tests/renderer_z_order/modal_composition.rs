use super::*;
use crate::{
    core::{
        app::{AppContext, AppRoot, Screen, ScreenContext, ScreenFrameContext},
        layout::{Alignment, Justification, LayoutResult},
        paint::{ModalPaintBand, PaintSink},
        widget::{LayoutContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::{button::Button, label::Label, panel::Panel, screen_host::ScreenHost, text_field::TextField},
};

struct Rows([RowId; 4]);
impl DataSource for Rows {
    fn row_ids(&self) -> &[RowId] {
        &self.0
    }
    fn extent(&self) -> Extent {
        Extent::Exact(self.0.len())
    }
    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }
    fn read_cell(&self, row: RowId, _: ColumnId) -> ValueState<CellValue> {
        ValueState::Ready(CellValue::String(format!("Base row {} must stay below modal", row.raw())))
    }
    fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
        Default::default()
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        Vec::new()
    }
}

// A real base owner emits mixed-pipeline OVERLAY output, not a simulated modal.
struct BaseOverlay {
    id: WidgetInternalId,
}
impl WidgetDowncast for BaseOverlay {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl Widget for BaseOverlay {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn layout(&mut self, _: &mut LayoutContext, _: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(Size::new(1.0, 1.0))
    }
    fn paint(&self, _: &mut crate::core::widget::PaintContext, _: RectF, _: &[NodeId]) {}
    fn paint_overlay(&self, cx: &mut crate::core::widget::PaintContext, _: RectF, _: crate::utils::id::TreeWidgetId) {
        use crate::core::paint::Color;
        cx.scene
            .push_rect(RectF::new(15.0, 20.0, 290.0, 160.0), Color::from_srgb(0.8, 0.0, 0.0, 1.0), 4000, None);
        cx.scene
            .push_image(RectF::new(20.0, 25.0, 260.0, 150.0), 359_260, RectF::new(0.0, 0.0, 1.0, 1.0), Color::WHITE, 4001, None);
        let mut path = Path::new();
        path.move_to(25.0, 25.0);
        path.line_to(280.0, 25.0);
        path.line_to(280.0, 170.0);
        path.close();
        cx.scene.push_path(path, Color::from_srgb(0.8, 0.0, 0.0, 1.0), 4002, None);
        let run = cx.text_engine.shape("HIGH BASE OVERLAY", 24.0);
        cx.text_engine.draw(&run, 45.0, 80.0, Color::WHITE, 4003, cx.scene);
    }
    fn handle_event(&mut self, _: &mut EventContext, _: &Event, _: EventPhase) -> bool {
        false
    }
}

struct Base {
    placeholder: Label,
}
impl Screen for Base {
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::column()));
        let mut list = ListView::new(Rows([1, 2, 3, 4].map(RowId::from_raw)));
        list.add_column_raw("Task", Column::with_id(ColumnId::from_raw(1), 300.0));
        list.finalize_config();
        let scroll = list.take_body_scroll_area();
        let body = list.create_body_widget();
        let list = cx.tree.add_child(root, Box::new(list), None, 0);
        cx.tree.set_flex(list, FlexParams::flexible(1.0));
        let scroll = cx.tree.add_child(list, Box::new(scroll), None, 0);
        let body = cx.tree.add_child(scroll, Box::new(body), None, 0);
        cx.tree
            .node_mut(scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);
        cx.tree.add_child(root, Box::new(BaseOverlay { id: WidgetInternalId::new() }), None, 0);
        &mut self.placeholder
    }
    fn handle_input(&mut self, _: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
        false
    }
}

struct OrdinaryModal {
    placeholder: Label,
    roots:       Rc<Cell<Option<[NodeId; 3]>>>,
}
impl Screen for OrdinaryModal {
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::column().with_align_items(Alignment::Center).with_justify_content(Justification::Center)));
        let panel = cx.tree.add_child(root, Box::new(Label::new("")), None, 0);
        cx.tree.set_flex(panel, FlexParams::fixed(250.0));
        let body = cx.tree.add_child(panel, Box::new(Flex::column().with_spacing(6.0)), None, 0);
        cx.tree.add_child(body, Box::new(Label::new("New item")), None, 0);
        let field = cx.tree.add_child(body, Box::new(TextField::new().with_text("Ordinary text")), None, 0);
        let choice = cx
            .tree
            .add_child(body, Box::new(ComboBox::simple(vec!["First".into(), "Second".into()])), None, 0);
        cx.tree.add_child(body, Box::new(Button::with_text("Create")), None, 0);
        cx.tree.replace_widget_only(
            panel,
            Box::new(
                Panel::new(body)
                    .with_background(crate::core::paint::Color::from_srgb(0.95, 0.95, 0.95, 1.0))
                    .with_radius(0.0),
            ),
        );
        self.roots.set(Some([panel, field, choice]));
        &mut self.placeholder
    }
    fn handle_input(&mut self, _: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
        false
    }
}

fn scene(frame: &crate::core::app::RetainedSceneTestFrame) -> SceneGraph {
    let mut b = SceneBuilder::new();
    b.set_clear_color(Theme::light().colors.surfaces.base0.into());
    b.push_retained_fragment(frame.scene_root.clone().into());
    b.build()
}

fn assert_same_pixels(expected: &[u8], actual: &[u8], scale: f32, subject: &str) {
    if expected != actual {
        let first = expected
            .iter()
            .zip(actual)
            .position(|(a, b)| a != b)
            .unwrap_or(expected.len().min(actual.len()));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/qualification/modal-pixel-difference")
            .join(format!("{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("expected.rgba"), expected).unwrap();
        std::fs::write(dir.join("actual.rgba"), actual).unwrap();
        panic!("{subject} at DPR {scale}: first byte {first}, lengths {}/{}, actual GPU readbacks {}", expected.len(), actual.len(), dir.display());
    }
}

#[test]
fn app_root_modal_composition_mixed_pipeline_schedule_and_metal_1x_2x() {
    for scale in [1.0, 2.0] {
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(320, 220, scale).expect("actual GPU required");
        assert_eq!(renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
        renderer.register_image_rgba8_srgb(359_260, 1, 1, &[210, 0, 0, 255]);
        let theme = Theme::light();
        let icons = builtin_registry();
        let mut tree = WidgetTree::new();
        let host = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(theme.clone()), host);
        app.push_screen(Box::new(Base { placeholder: Label::new("") }));
        app.rebuild_active_view(&mut tree);
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let constraints = Constraints::tight(Size::new(320.0, 220.0));
        let base = frames.frame(&mut tree, host, constraints, &theme, &mut text, &icons);
        let roots = Rc::new(Cell::new(None));
        app.open_modal(Box::new(OrdinaryModal {
            placeholder: Label::new(""),
            roots:       roots.clone(),
        }));
        app.rebuild_active_view(&mut tree);
        let frame = frames.frame(&mut tree, host, constraints, &theme, &mut text, &icons);
        let [panel, field, choice] = roots.get().unwrap();
        assert_eq!(app.overlay_root.top().unwrap().mounted_node, app.active_modal_input_root_node());
        for id in [panel, field, choice] {
            assert_eq!(tree.modal_band(tree.widget_id_for_node(id).unwrap()), Some(ModalPaintBand::Modal(0)));
        }
        let render = |renderer: &mut WgpuRenderer, scene: SceneGraph| {
            let plan = DrawPlanBuilder::new()
                .build_multi(&HashMap::from([(surface, scene)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                .unwrap();
            let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("modal Compile");
            let data = compiled.surface_compiled_data(surface).unwrap();
            assert!(data.draw_commands.windows(2).all(|pair| pair[0].order() <= pair[1].order()));
            if data.draw_commands.iter().any(|c| c.order().modal_band().is_some()) {
                assert!(data.draw_commands[..data.draw_ranges.main.end].iter().all(SurfaceDrawCommand::in_main_underlay));
                let base_overlay = data.draw_commands.iter().position(|c| c.z_index() == 4003).unwrap();
                let modal_main = data
                    .draw_commands
                    .iter()
                    .position(|c| c.order().modal_band() == Some(ModalPaintBand::Modal(0)))
                    .unwrap();
                assert!(base_overlay < modal_main);
                assert!(data.draw_commands[modal_main..].iter().any(|c| matches!(c, SurfaceDrawCommand::Text { .. })));
            }
            read_compiled_surface(renderer, &compiled, surface).expect("actual modal GPU readback")
        };
        let before = render(&mut renderer, scene(&base));
        let pixels = render(&mut renderer, scene(&frame));
        let rect = tree.get_absolute_paint_rect(panel).unwrap();
        let sample = |pixels: &[u8]| {
            let x = ((rect.x + rect.width - 4.0) * scale) as usize;
            let y = ((rect.y + 8.0) * scale) as usize;
            let i = (y * (320.0 * scale) as usize + x) * 4;
            pixels[i..i + 3].to_vec()
        };
        assert_ne!(sample(&before), sample(&pixels));
        assert!(sample(&pixels).iter().all(|v| *v > 220), "opaque ordinary Panel must cover every base family");
        let fresh = {
            let _paint = crate::core::rect_authority::PaintAuthorityGuard::enter();
            crate::core::app::paint_tree(
                &tree,
                host,
                &theme,
                &mut text,
                &icons,
                0,
                &crate::core::animation::Timeline::new(),
                &Default::default(),
                scale,
                None,
                &mut Vec::new(),
                None,
                None,
                KeyboardAuthorityMode::Navigation,
            )
            .0
        };
        assert_same_pixels(&pixels, &render(&mut renderer, fresh), scale, "fresh/retained use the same modal declaration");
        app.close_modal();
        app.rebuild_active_view(&mut tree);
        assert!(!tree.has_modal_composition());
        assert!(tree.node(panel).is_none());
        let restored = frames.frame(&mut tree, host, constraints, &theme, &mut text, &icons);
        assert_same_pixels(&before, &render(&mut renderer, scene(&restored)), scale, "no-modal behavior is unchanged");
    }
}

struct DateModal {
    placeholder: Label,
    picker:      Rc<Cell<Option<NodeId>>>,
}
impl Screen for DateModal {
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
    fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
        cx.push_toast("Window notice", 5000, None);
    }
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Label::new("")));
        let body = cx.tree.add_child(root, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        cx.tree.add_child(body, Box::new(Label::new("Date in ordinary modal")), None, 0);
        let picker = cx.tree.add_child(
            body,
            Box::new(
                crate::widgets::DateTimePicker::new(crate::model::date_time::DateTimeSelection::Date(
                    crate::model::date_value::DateValue::new(2026, 11, 20).unwrap(),
                ))
                .unwrap(),
            ),
            None,
            0,
        );
        cx.tree.replace_widget_only(root, Box::new(Panel::new(body)));
        self.picker.set(Some(picker));
        &mut self.placeholder
    }
    fn handle_input(&mut self, _: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
        false
    }
}

#[test]
fn app_root_modal_composition_date_export_dialog_and_window_foreground_1x_2x() {
    use crate::widgets::dialog::{Dialog, DialogButton, DialogConfig};
    for scale in [1.0, 2.0] {
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(640, 480, scale).expect("actual GPU required");
        renderer.register_image_rgba8_srgb(359_260, 1, 1, &[210, 0, 0, 255]);
        let theme = Theme::light();
        let icons = builtin_registry();
        let mut tree = WidgetTree::new();
        let host = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(theme.clone()), host);
        app.push_screen(Box::new(Base { placeholder: Label::new("") }));
        let picker = Rc::new(Cell::new(None));
        app.open_modal(Box::new(DateModal {
            placeholder: Label::new(""),
            picker:      picker.clone(),
        }));
        app.rebuild_active_view(&mut tree);
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let constraints = Constraints::tight(Size::new(640.0, 480.0));
        frames.frame(&mut tree, host, constraints, &theme, &mut text, &icons);
        let picker = picker.get().unwrap();
        let owner = tree.widget_id_for_node(picker).unwrap();
        let token = tree.concrete_mount(owner).unwrap();
        let rect = tree.get_absolute_paint_rect(picker).unwrap();
        let pos = Point::new(rect.x + 5.0, rect.y + rect.height * 0.5);
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        for event in [
            FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            },
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            },
        ] {
            router.route_input_event(
                &mut tree,
                event,
                Some(app.active_input_root_node()),
                &mut text,
                None,
                &mut state,
                &mut app.context.registry.binding_registry,
            );
        }
        assert!(
            tree.node(picker)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<crate::widgets::DateTimePicker>()
                .unwrap()
                .window_popup_open()
        );
        let popup = frames.frame(&mut tree, host, constraints, &theme, &mut text, &icons);
        let compile = |renderer: &mut WgpuRenderer, frame: &crate::core::app::RetainedSceneTestFrame| {
            let plan = DrawPlanBuilder::new()
                .build_multi(&HashMap::from([(surface, scene(frame))]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                .unwrap();
            renderer.compile_multi(&plan).unwrap().expect_ready("modal popup Compile")
        };
        let compiled = compile(&mut renderer, &popup);
        assert!(
            compiled
                .surface_compiled_data(surface)
                .unwrap()
                .draw_commands
                .iter()
                .any(|c| c.order().modal_band() == Some(ModalPaintBand::Modal(0)) && c.z_index() >= LAYER_OVERLAY)
        );
        read_compiled_surface(&renderer, &compiled, surface).expect("real popup submission/readback");
        app.open_modal(Box::new(Dialog::new(
            DialogConfig {
                title:                    "Confirm action".into(),
                body:                     "An ordinary later modal".into(),
                buttons:                  vec![DialogButton {
                    label:      "Cancel".into(),
                    key:        "cancel".into(),
                    is_default: false,
                    is_cancel:  true,
                }],
                dismiss_on_escape:        true,
                dismiss_on_outside_click: false,
            },
            crate::model::dialog::DialogHandle::new(),
        )));
        app.rebuild_active_view(&mut tree);
        let stacked = frames.frame(&mut tree, host, constraints, &theme, &mut text, &icons);
        let compiled = compile(&mut renderer, &stacked);
        let commands = &compiled.surface_compiled_data(surface).unwrap().draw_commands;
        let lower_last = commands.iter().rposition(|c| c.order().modal_band() == Some(ModalPaintBand::Modal(0))).unwrap();
        let top_first = commands.iter().position(|c| c.order().modal_band() == Some(ModalPaintBand::Modal(1))).unwrap();
        let foreground = commands
            .iter()
            .position(|c| c.order().modal_band() == Some(ModalPaintBand::WindowForeground))
            .unwrap();
        assert!(lower_last < top_first && top_first < foreground);
        assert_eq!(tree.concrete_mount(owner).as_ref(), Some(&token));
        read_compiled_surface(&renderer, &compiled, surface).expect("real stacked modal submission/readback");
        app.close_modal();
        app.rebuild_active_view(&mut tree);
        assert_eq!(tree.concrete_mount(owner).as_ref(), Some(&token));
        app.close_modal();
        app.rebuild_active_view(&mut tree);
        assert!(tree.find_by_id(owner).is_none() && !token.is_live());
        let retired = frames.frame(&mut tree, host, constraints, &theme, &mut text, &icons);
        let compiled = compile(&mut renderer, &retired);
        assert!(
            compiled
                .surface_compiled_data(surface)
                .unwrap()
                .draw_commands
                .iter()
                .all(|c| c.order().modal_band().is_none())
        );
    }
}

struct PopoverOverlay {
    id: WidgetInternalId,
}
impl WidgetDowncast for PopoverOverlay {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl Widget for PopoverOverlay {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn layout(&mut self, _: &mut LayoutContext, _: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(Size::new(1.0, 1.0))
    }
    fn paint(&self, cx: &mut crate::core::widget::PaintContext, _: RectF, _: &[NodeId]) {
        cx.scene
            .push_rect(RectF::new(20.0, 50.0, 12.0, 12.0), crate::core::paint::Color::from_srgb(0.0, 0.8, 0.0, 1.0), 0, None);
    }
    fn paint_overlay(&self, cx: &mut crate::core::widget::PaintContext, _: RectF, _: crate::utils::id::TreeWidgetId) {
        cx.scene
            .push_rect(RectF::new(20.0, 50.0, 12.0, 12.0), crate::core::paint::Color::from_srgb(0.0, 0.0, 0.8, 1.0), LAYER_OVERLAY + 9, None);
    }
}

#[test]
fn anchored_popover_mixed_pipeline_stock_export_and_foreground_gpu_1x_2x() {
    use crate::core::app::app_root_overlay_input_tests::anchored_popover_tests::gpu_witness;
    for scale in [1.0, 2.0] {
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(640, 480, scale).expect("actual GPU required for anchored Popover");
        renderer.register_image_rgba8_srgb(359_260, 1, 1, &[210, 0, 0, 255]);
        let witness = gpu_witness(scale, Box::new(BaseOverlay { id: WidgetInternalId::new() }), Box::new(PopoverOverlay { id: WidgetInternalId::new() }));
        let render = |renderer: &mut WgpuRenderer, frame: &crate::core::app::RetainedSceneTestFrame| {
            let plan = DrawPlanBuilder::new()
                .build_multi(&HashMap::from([(surface, scene(frame))]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                .unwrap();
            let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("anchored Popover Compile");
            let data = compiled.surface_compiled_data(surface).unwrap();
            assert!(data.draw_commands.windows(2).all(|p| p[0].order() <= p[1].order()));
            let pixels = read_compiled_surface(renderer, &compiled, surface).expect("actual Popover GPU submission and readback");
            (compiled, pixels)
        };
        let (baseline, base) = render(&mut renderer, &witness.base);
        let original_order: Vec<_> = baseline
            .surface_compiled_data(surface)
            .unwrap()
            .draw_commands
            .iter()
            .map(|command| (command.order(), command.z_index()))
            .collect();
        for (frame, name) in [(&witness.denied, "placement denial"), (&witness.withdrawn, "pending withdrawal")] {
            let (compiled, pixels) = render(&mut renderer, frame);
            let order: Vec<_> = compiled
                .surface_compiled_data(surface)
                .unwrap()
                .draw_commands
                .iter()
                .map(|command| (command.order(), command.z_index()))
                .collect();
            assert_eq!(original_order, order, "{name} preserves the original no-popup command sequence");
            assert_same_pixels(&base, &pixels, scale, name);
        }
        let (compiled, body) = render(&mut renderer, &witness.body);
        let commands = &compiled.surface_compiled_data(surface).unwrap().draw_commands;
        let base_overlay = commands.iter().rposition(|c| c.order().modal_band().is_none() && c.z_index() == 4003).unwrap();
        let first_body = commands
            .iter()
            .position(|c| c.order().modal_band() == Some(ModalPaintBand::AnchoredPopover))
            .unwrap();
        let last_body = commands
            .iter()
            .rposition(|c| c.order().modal_band() == Some(ModalPaintBand::AnchoredPopover))
            .unwrap();
        let foreground = commands
            .iter()
            .position(|c| c.order().modal_band() == Some(ModalPaintBand::WindowForeground))
            .unwrap();
        assert!(base_overlay < first_body && last_body < foreground);
        let rgb = |bytes: &[u8], x: f32, y: f32| {
            let i = (((y * scale) as usize) * (640.0 * scale) as usize + (x * scale) as usize) * 4;
            bytes[i..i + 3].to_vec()
        };
        let r = witness.body_rect;
        let sample = (r.x + r.width.min(290.0) - 4.0, r.y + 4.0);
        assert_ne!(rgb(&base, sample.0, sample.1), rgb(&body, sample.0, sample.1));
        assert!(rgb(&body, sample.0, sample.1).iter().all(|v| *v > 220), "ordinary opaque body covers the mixed base Overlay");
        let top = rgb(&body, 24.0, 54.0);
        assert!(top[2] > 150 && top[0] < 30 && top[1] < 30, "Popover Overlay follows its own Main and every base family: {top:?}");
        let (compiled, popup) = render(&mut renderer, &witness.popup);
        let commands = &compiled.surface_compiled_data(surface).unwrap().draw_commands;
        assert!(
            commands
                .iter()
                .any(|c| c.order().modal_band() == Some(ModalPaintBand::AnchoredPopover) && c.z_index() >= LAYER_OVERLAY)
        );
        let last_body = commands
            .iter()
            .rposition(|c| c.order().modal_band() == Some(ModalPaintBand::AnchoredPopover))
            .unwrap();
        let foreground = commands
            .iter()
            .position(|c| c.order().modal_band() == Some(ModalPaintBand::WindowForeground))
            .unwrap();
        assert!(last_body < foreground);
        assert_ne!(body, popup, "the real stock export was encoded and read back");
        let (_, fresh_cache) = render(&mut renderer, &witness.fresh);
        assert_same_pixels(&popup, &fresh_cache, scale, "fresh and retained caches with the same appearance share the Popover prefix");
        println!("anchored Popover DPR {scale}: actual adapter {:?}, {} readback bytes", renderer.gpu_resources().adapter.get_info(), popup.len());
    }
}

#[cfg(target_os = "macos")]
#[test]
fn hal421_choice_workspace_actual_metal() {
    use crate::core::app::app_root_overlay_input_tests::anchored_popover_tests::hal421_render_witness;
    use std::{io::Write, time::{SystemTime, UNIX_EPOCH}};

    let output = std::env::temp_dir().join(format!("hal421-choice-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&output).unwrap();
    println!("HAL421 actual Metal frames {}", output.display());
    let height = 520;
    for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        for width in [820, 420] {
            let witness = hal421_render_witness(theme.clone(), width as f32, height as f32, name == "light" && width == 820);
            let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, 1.0).expect("ordinary Metal for choice composition");
            assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
            let mut closed = None;
            for (phase, frame) in &witness.frames {
                let plan = DrawPlanBuilder::new().build_multi(&HashMap::from([(surface, scene(frame))]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| 1.0, 0).unwrap();
                let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("choice workspace Compile");
                let data = compiled.surface_compiled_data(surface).unwrap();
                assert!(!matches!(data.text_realization().outcome(), crate::renderer::TextRealizationOutcome::Unavailable(_)));
                assert!(data.draw_commands.windows(2).all(|commands| commands[0].order() <= commands[1].order()));
                if phase == "action-popup" || phase == "independent-pin" || phase == "scrolled-actions" {
                    assert!(data.draw_commands.iter().any(|command| command.order().modal_band() == Some(ModalPaintBand::AnchoredPopover)));
                }
                let pixels = read_compiled_surface(&renderer, &compiled, surface).expect("actual Metal choice readback");
                if phase == "closed" {
                    // This is the actual trailing filled stock icon's path
                    // bounds. Text, the swatch and the disclosure are outside it.
                    let rect = witness.closed_icon;
                    let mut foreground = 0;
                    for y in rect.y.floor().max(0.0) as usize..rect.bottom().ceil().min(height as f32) as usize {
                        for x in rect.x.floor().max(0.0) as usize..rect.right().ceil().min(width as f32) as usize {
                            let pixel = &pixels[(y * width as usize + x) * 4..][..3];
                            if (name == "light" && pixel.iter().all(|value| *value < 150)) || (name == "dark" && pixel.iter().all(|value| *value > 150)) {
                                foreground += 1;
                            }
                        }
                    }
                    assert!(foreground >= 4, "actual trailing icon pixels in {name}/{width}: {foreground}");
                    println!("HAL421 trailing icon {name}/{width}: {foreground} foreground pixels in {rect:?}");
                }
                if phase == "closed" || phase == "passive-popup" {
                    let green = pixels.chunks_exact(4).filter(|pixel| pixel[0].abs_diff(0x36) < 12 && pixel[1].abs_diff(0x96) < 12 && pixel[2].abs_diff(0x6a) < 12).count();
                    assert!(green > 8, "the actual selected Forest swatch reaches Metal {name}/{width}/{phase} ({green} pixels)");
                    if phase == "passive-popup" {
                        let blue = pixels.chunks_exact(4).filter(|pixel| pixel[0].abs_diff(0x48) < 12 && pixel[1].abs_diff(0x89) < 12 && pixel[2].abs_diff(0xe8) < 12).count();
                        assert!(blue > 8, "the other duplicate-caption option's swatch reaches Metal");
                    }
                }
                if let Some(base) = &closed {
                    if phase == "passive-popup" || phase == "action-popup" {
                        let changed = pixels.chunks_exact(4).zip(Vec::<u8>::as_slice(base).chunks_exact(4)).filter(|(left, right)| left != right).count();
                        assert!(changed > 100, "actual popup changes the ordinary rendered window");
                    }
                } else {
                    closed = Some(pixels.clone());
                }
                let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(output.join(format!("{name}-{width}-{phase}.ppm"))).unwrap();
                write!(file, "P6\n{width} {height}\n255\n").unwrap();
                for pixel in pixels.chunks_exact(4) { file.write_all(&pixel[..3]).unwrap(); }
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn hal422_records_workspace_actual_metal() {
    use crate::core::app::app_root_overlay_input_tests::anchored_popover_tests::hal422_render_witness;
    use std::{io::Write, time::{SystemTime, UNIX_EPOCH}};

    let output = std::env::temp_dir().join(format!("hal422-bars-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&output).unwrap();
    println!("HAL422 actual Metal frames {}", output.display());
    for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        let clear_color = theme.colors.surfaces.base0.into();
        let witness = hal422_render_witness(theme, name == "light");
        let mut sizes: Vec<_> = witness.frames.iter().map(|(_, width, height, _)| (*width, *height)).collect();
        sizes.sort_unstable();
        sizes.dedup();
        for (width, height) in sizes {
            let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, 1.0).expect("ordinary Metal for status and pinned bars");
            assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
            for (phase, _, _, frame) in witness.frames.iter().filter(|(_, w, h, _)| (*w, *h) == (width, height)) {
                let mut current_scene = scene(frame);
                // Ordinary scene construction uses the active theme's base0.
                current_scene.clear_color = clear_color;
                let plan = DrawPlanBuilder::new().build_multi(&HashMap::from([(surface, current_scene)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| 1.0, 0).unwrap();
                let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("records workspace Compile");
                let data = compiled.surface_compiled_data(surface).unwrap();
                assert!(!matches!(data.text_realization().outcome(), crate::renderer::TextRealizationOutcome::Unavailable(_)));
                assert!(data.draw_commands.windows(2).all(|commands| commands[0].order() <= commands[1].order()));
                if phase.contains("customization") || phase.contains("popup") {
                    assert!(data.draw_commands.iter().any(|command| command.order().modal_band() == Some(ModalPaintBand::AnchoredPopover)));
                }
                let pixels = read_compiled_surface(&renderer, &compiled, surface).expect("actual Metal bar readback");
                let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(output.join(format!("{name}-{width}-{phase}.ppm"))).unwrap();
                write!(file, "P6\n{width} {height}\n255\n").unwrap();
                for pixel in pixels.chunks_exact(4) { file.write_all(&pixel[..3]).unwrap(); }
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn records_visual_builtin_icon_sheet_actual_metal() {
    use crate::core::text_engine::TextEngine;
    use std::{
        io::Write,
        time::{SystemTime, UNIX_EPOCH},
    };
    let output =
        std::env::temp_dir().join(format!("records-icons-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&output).unwrap();
    println!("RECORDS actual icon sheets {}", output.display());
    let registry = builtin_registry();
    for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        for density in [1u32, 2] {
            for stock_presentation in [false, true] {
                let (width, height) = (420 * density, (registry.len() as u32 * 26 + 40) * density);
                let scale = density as f32;
                let (mut renderer, compositor, surface) =
                    setup_with_size_and_scale(width / density, height / density, scale).expect("ordinary offscreen Metal icon path");
                assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
                renderer.text_engine_mut().set_scale(scale);
                let mut builder = SceneBuilder::with_scale_factor(scale);
                let mut row = 0;
                for icon in registry.iter() {
                    let y = 30.0 + row as f32 * 26.0;
                    let text = renderer.text_engine_mut().shape(icon.name, 12.0);
                    renderer
                        .text_engine_mut()
                        .draw(&text, 8.0, y, theme.colors.typography.primary, 10, &mut builder);
                    for (column, size) in [12.0, 14.0, 16.0, 12.0, 14.0, 16.0].into_iter().enumerate() {
                        let color = if column < 3 { theme.colors.icons.primary } else { theme.colors.icons.muted };
                        let icon = if stock_presentation { registry.presentation(icon, size) } else { icon };
                        PaintSink::push_icon(&mut builder, icon, 145.0 + column as f32 * 42.0, y, size, color, 1);
                        let bounds = icon
                            .layers
                            .iter()
                            .map(|layer| layer.path.bounds())
                            .reduce(|a, b| {
                                let x = a.x.min(b.x);
                                let y = a.y.min(b.y);
                                RectF::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
                            })
                            .unwrap();
                        println!(
                            "ICON {name} {density}x {} size={size} projected-ink={}x{}",
                            icon.name,
                            bounds.width * size / icon.viewbox_width * scale,
                            bounds.height * size / icon.viewbox_height * scale
                        );
                    }
                    row += 1;
                }
                assert_eq!(row, registry.len());
                let mut scene = builder.build();
                scene.clear_color = theme.colors.surfaces.base0.into();
                let plan = DrawPlanBuilder::new()
                    .build_multi(&HashMap::from([(surface, scene)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                    .unwrap();
                let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("builtin icon sheet Compile");
                let pixels = read_compiled_surface(&renderer, &compiled, surface).expect("actual Metal icon pixels");
                assert_eq!(pixels.len(), width as usize * height as usize * 4, "physical capture extent matches the recorded grid");
                let background = &pixels[..3];
                for (row, icon) in registry.iter().enumerate() {
                    for (column, size) in [12u32, 14, 16, 12, 14, 16].into_iter().enumerate() {
                        let origin = ((145 + column as u32 * 42) * density, (30 + row as u32 * 26) * density);
                        let mut ink = Vec::new();
                        for y in 0..size * density {
                            for x in 0..size * density {
                                let offset = ((origin.1 + y) * width + origin.0 + x) as usize * 4;
                                if pixels[offset..offset + 3].iter().zip(background).any(|(a, b)| a.abs_diff(*b) > 32) {
                                    ink.push((x, y));
                                }
                            }
                        }
                        assert!(!ink.is_empty(), "{} {name} {density}x size={size} column={column} has actual rendered ink", icon.name);
                        let ink_width = ink.iter().map(|(x, _)| *x).max().unwrap() - ink.iter().map(|(x, _)| *x).min().unwrap() + 1;
                        let ink_height = ink.iter().map(|(_, y)| *y).max().unwrap() - ink.iter().map(|(_, y)| *y).min().unwrap() + 1;
                        let minimum = match icon.id {
                            IconId::CHECK => Some((6, 5)),
                            IconId::CHEVRON_DOWN => Some((6, 3)),
                            IconId::CHEVRON_LEFT | IconId::CHEVRON_RIGHT => Some((3, 6)),
                            IconId::FILE => Some((5, 7)),
                            IconId::CLOSE => Some((5, 5)),
                            _ => None,
                        };
                        if let Some((w, h)) = minimum {
                            assert!(
                                ink_width >= w * density && ink_height >= h * density,
                                "{} {name} {density}x size={size} actual ink={ink_width}x{ink_height}",
                                icon.name
                            );
                        }
                    }
                }
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(output.join(format!("{name}-{density}x-{}.ppm", if stock_presentation { "stock" } else { "raw" })))
                    .unwrap();
                write!(file, "P6\n{width} {height}\n255\n").unwrap();
                for pixel in pixels.chunks_exact(4) {
                    file.write_all(&pixel[..3]).unwrap();
                }
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn records_visual_trigger_states_actual_metal() {
    use crate::core::app::app_root_overlay_input_tests::anchored_popover_tests::records_trigger_render_witness;
    use std::{
        io::Write,
        time::{SystemTime, UNIX_EPOCH},
    };
    let output =
        std::env::temp_dir().join(format!("records-triggers-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&output).unwrap();
    println!("RECORDS actual trigger frames {}", output.display());
    let light = Theme::light();
    let dark = Theme::dark();
    assert_eq!(light.geometry.button.radius, 0.0);
    assert_eq!(dark.geometry.button.radius, 2.0);
    let mut dark_legacy = dark.clone();
    dark_legacy.geometry.button.radius = 0.0;
    let mut small = light.clone();
    small.geometry.button.radius = 7.0;
    small.radii.s = 0.5;
    small.radii.r0 = 0.25;
    let mut capped = dark.clone();
    capped.geometry.button.radius = 1.0;
    capped.radii.s = 6.0;
    capped.radii.r0 = 0.75;
    let mut square = small.clone();
    square.radii.s = 0.0;
    for (name, theme, expected) in [
        ("light", light, 2.0),
        ("dark", dark, 2.0),
        ("dark-legacy-radius", dark_legacy, 2.0),
        ("authored-small", small, 0.5),
        ("authored-capped", capped, 2.0),
        ("authored-square", square, 0.0),
    ] {
        assert_eq!(theme.chrome_radius(crate::core::theme::ControlChromeCategory::RaisedClickable, theme.radii.s, false), expected);
        for width in [510, 270] {
            let witness = records_trigger_render_witness(theme.clone(), width);
            let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, 200, 1.0).expect("ordinary trigger comparison Metal");
            assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
            for (phase, _, _, frame) in witness.frames {
                let mut current = scene(&frame);
                current.clear_color = theme.colors.surfaces.base0.into();
                let plan = DrawPlanBuilder::new()
                    .build_multi(&HashMap::from([(surface, current)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| 1.0, 0)
                    .unwrap();
                let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("trigger state Compile");
                let pixels = read_compiled_surface(&renderer, &compiled, surface).unwrap();
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(output.join(format!("{name}-{width}-{phase}.ppm")))
                    .unwrap();
                write!(file, "P6\n{width} 200\n255\n").unwrap();
                for pixel in pixels.chunks_exact(4) {
                    file.write_all(&pixel[..3]).unwrap();
                }
            }
        }
    }
}
