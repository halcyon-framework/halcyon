use super::*;
use crate::{
    core::{event::InteractionDomains, layout::Alignment, theme::DensityMode},
    widgets::{
        checkbox::Checkbox,
        label::Label,
        split_pane::{SplitPane, SplitPaneDividerVisibility, SplitPaneInteractionPolicy},
    },
};

#[test]
fn desktop_data_numeric_captions_use_real_width_in_all_cell_painter_paths() {
    use crate::{
        core::{text_engine::GlyphRun, widget::PaintContext},
        widgets::list_view::{CellPainter, DefaultCellPainter},
    };

    struct Captions([RowId; 1]);
    impl DataSource for Captions {
        fn row_ids(&self) -> &[RowId] {
            &self.0
        }
        fn extent(&self) -> Extent {
            Extent::Exact(self.0.len())
        }
        fn mode(&self) -> UniverseMode {
            UniverseMode::Snapshot
        }
        fn read_cell(&self, _: RowId, column: ColumnId) -> ValueState<CellValue> {
            ValueState::Ready(match column.raw() {
                1 => CellValue::Int(123),
                2 => CellValue::Float(4.25),
                _ => CellValue::String("4.25".into()),
            })
        }
        fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
            CellCapabilities {
                editable: false,
                committable: false,
                ..Default::default()
            }
        }
        fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
            Vec::new()
        }
    }

    struct Prepared;
    impl CellPainter for Prepared {
        fn paint_cell(
            &self,
            cx: &mut PaintContext,
            rect: RectF,
            row: RowId,
            column: ColumnId,
            value: ValueState<CellValue>,
            _: Option<&GlyphRun>,
            selected: bool,
            size: f32,
            padding: f32,
        ) {
            let run = match value {
                ValueState::Ready(CellValue::Int(_)) => cx.theme.ui_value(size).shape(cx.text_engine, "123"),
                ValueState::Ready(CellValue::Float(_)) => cx.theme.ui_value(size).shape(cx.text_engine, "4.25"),
                _ => cx.theme.ui_body(size).shape(cx.text_engine, "4.25"),
            };
            DefaultCellPainter.paint_cell(cx, rect, row, column, value, Some(&run), selected, size, padding);
        }
    }

    fn captions(nodes: &[SceneNode], positions: &mut Vec<(String, f32)>) {
        for node in nodes {
            match node {
                SceneNode::Text(node) => positions.push((node.text.clone(), node.position.x)),
                SceneNode::Clip(node) => captions(&node.children, positions),
                SceneNode::Scroll(node) => captions(&node.children, positions),
                SceneNode::Layer(node) => captions(&node.children, positions),
                SceneNode::RetainedFragment(node) => captions(&node.children, positions),
                _ => {}
            }
        }
    }

    for theme in [Theme::dark(), Theme::light()] {
        for painter in [None, Some(Box::new(DefaultCellPainter) as Box<dyn CellPainter>), Some(Box::new(Prepared))] {
            let mut list = ListView::new(Captions([RowId::new()]));
            for id in 1..=3 {
                let column = Column::with_id(ColumnId::from_raw(id), 100.0);
                let column = if id == 1 { column.with_scroll_domain(ColumnScrollDomain::PinnedLeft) } else { column };
                list.add_column_raw("", column);
            }
            if let Some(painter) = painter {
                list.set_cell_painter(painter);
            }
            let layout = list.take_body_scroll_area();
            let body = list.create_body_widget();
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(list), None, 0);
            let scroll = tree.add_child(root, Box::new(layout), None, 0);
            let body = tree.add_child(scroll, Box::new(body), None, 0);
            tree.node_mut(scroll)
                .unwrap()
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<ScrollArea>()
                .unwrap()
                .wire_content(body);
            let mut frames = RetainedSceneTestHarness::new();
            let mut text = FontManagerTextEngine::new_with_system_ui();
            frames.frame(&mut tree, root, Constraints::tight(Size::new(312.0, 110.0)), &theme, &mut text, &builtin_registry());

            let mut positions = Vec::new();
            let owner = tree.widget_id_for_node(body).unwrap();
            captions(&frames.local_fragment(owner).unwrap(), &mut positions);
            positions.sort_by(|a, b| a.1.total_cmp(&b.1));
            let font = theme.ui_value(theme.typography.font_size);
            let expected = { [92.0 - font.shape(&mut text, "123").width, 192.0 - font.shape(&mut text, "4.25").width, 208.0] };
            assert_eq!(positions.iter().map(|(text, _)| text.as_str()).collect::<Vec<_>>(), ["123", "4.25", "4.25"]);
            for ((_, actual), expected) in positions.iter().zip(expected) {
                assert!((actual - expected).abs() < 0.001, "caption x {actual} instead of {expected}");
            }
        }
    }
}

#[test]
fn property_editor_grid_continuity_and_actual_cues_real_metal() {
    use crate::{
        core::{math::snap_to_physical, paint::LAYER_FOCUS, theme::ControlChromeState as State},
        engines::cell_source::{Cell as PropertyCell, CellSource, PropertyValue, RowArchetype},
        widgets::{
            property_editor::{PropertyDataSource, PropertyEditor, PropertyNode, PropertyNodeKind},
            text_field::TextField,
        },
    };
    struct Properties {
        values:   HashMap<(u64, ColumnId), PropertyValue>,
        revision: u64,
    }
    impl CellSource for Properties {
        fn cell(&self, row: u64, column: ColumnId) -> Option<PropertyCell> {
            self.values.get(&(row, column)).cloned().map(|value| PropertyCell::new(value, true))
        }
        fn commit_cell(&mut self, row: u64, column: ColumnId, value: PropertyValue) -> bool {
            let Some(cell) = self.values.get_mut(&(row, column)) else { return false };
            *cell = value;
            self.revision += 1;
            true
        }
        fn revision(&self) -> u64 {
            self.revision
        }
        fn row_archetype(&self, row: u64) -> RowArchetype {
            if matches!(row, 1 | 6 | 9) { RowArchetype::Band } else { RowArchetype::Data }
        }
    }
    impl PropertyDataSource for Properties {
        fn nodes(&self) -> Vec<PropertyNode> {
            (1..=16)
                .map(|row| PropertyNode {
                    node_id:   row,
                    parent_id: match row {
                        1 | 9 => None,
                        7 => Some(6),
                        2..=8 => Some(1),
                        _ => Some(9),
                    },
                    label:     format!("Property {row}"),
                    kind:      match row {
                        1 | 9 => PropertyNodeKind::Section,
                        6 => PropertyNodeKind::SubSection,
                        _ => PropertyNodeKind::Data,
                    },
                })
                .collect()
        }
    }
    let artifact = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/evidence/hal391/property-grid-20261212");
    std::fs::create_dir_all(&artifact).unwrap();
    let mut receipts = Vec::new();
    for scale in [1.0, 2.0, 1.5, 1.25] {
        for dark in [false, true] {
            let theme = if dark {
                Theme::dark_with_density(DensityMode::Regular)
            } else {
                Theme::light_with_density(DensityMode::Regular)
            };
            let (mut renderer, compositor, surface) = setup_with_size_and_scale(640, 300, scale).expect("actual Metal required");
            assert_eq!(renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
            let mut view = PropertyEditor::new();
            view.add_name_column("Property");
            let value = view.add_value_column("Value");
            let default = view.add_value_column("Default");
            let mut values = HashMap::new();
            for row in (2..=16).filter(|row| !matches!(row, 6 | 9)) {
                for column in [value, default] {
                    let resident = matches!(row, 5 | 7 | 10..=16) || (row == 3 && column == value) || (row == 4 && column == default);
                    values.insert((row, column), if resident { PropertyValue::Bool(row % 2 == 0) } else { PropertyValue::String("Ordinary".into()) });
                }
            }
            view.set_data_source(Rc::new(std::cell::RefCell::new(Properties { values, revision: 0 })));
            let hts = view.hts_handle();
            for row in [1, 6, 9] {
                hts.borrow_mut().expand_by_id(row);
            }
            let body_widget = view.create_body_widget();
            let mut tree = WidgetTree::new();
            // The first complete physical row inside a fractional header begins
            // at pixel 1 on every tested Dark scale (SPEC-HAL-012 INV-012-GRAPHITE-PIXELS).
            let top = if dark { 0.2 } else { 0.0 };
            let padding = crate::core::layout::EdgeInsets::new(top, 0.0, 0.0, 0.0);
            let root = tree.create_root(Box::new(Flex::column().with_padding(padding)), None, 0);
            let view = tree.add_child(root, Box::new(view), None, 0);
            tree.set_flex(view, FlexParams::flexible(1.0));
            let scroll = tree.add_child(view, Box::new(ScrollArea::new_unwired()), None, 0);
            let body = tree.add_child(scroll, Box::new(body_widget), None, 0);
            tree.node_mut(scroll)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<ScrollArea>()
                .unwrap()
                .wire_content(body);
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let icons = builtin_registry();
            let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            let render = |tree: &mut WidgetTree, frames: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
                frames.frame_with_appearance(tree, root, Constraints::tight(Size::new(640.0, 300.0)), &theme, text, &icons, domains, WindowId::PRIMARY)
            };
            let route = |tree: &mut WidgetTree, text: &mut FontManagerTextEngine, domains: &mut InteractionDomains, router: &mut EventRouter, event| {
                router.route_input_event(tree, event, Some(root), text, None, domains.primary_state_mut(), &mut BindingRegistry::new());
            };
            let move_to =
                |tree: &mut WidgetTree, text: &mut FontManagerTextEngine, domains: &mut InteractionDomains, router: &mut EventRouter, pos, buttons| {
                    route(
                        tree,
                        text,
                        domains,
                        router,
                        FusedInputEvent::PointerMove {
                            window_id: WindowId::PRIMARY,
                            time: Instant::now(),
                            pos,
                            delta: (0.0, 0.0),
                            device: PointerDevice::Mouse,
                            buttons,
                        },
                    );
                };
            let press = |tree: &mut WidgetTree, text: &mut FontManagerTextEngine, domains: &mut InteractionDomains, router: &mut EventRouter, pos, count| {
                route(
                    tree,
                    text,
                    domains,
                    router,
                    FusedInputEvent::PointerDown {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        pos,
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                        click_count: count,
                    },
                );
            };
            let release = |tree: &mut WidgetTree, text: &mut FontManagerTextEngine, domains: &mut InteractionDomains, router: &mut EventRouter, pos| {
                route(
                    tree,
                    text,
                    domains,
                    router,
                    FusedInputEvent::PointerUp {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        pos,
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                    },
                );
            };
            let first = render(&mut tree, &mut frames, &mut text, &domains);
            let settled = render(&mut tree, &mut frames, &mut text, &domains);
            let initial = if settled.scene_built { settled } else { first };
            let owner = tree.node(body).unwrap().id;
            let mounts: Vec<_> = tree.cell_edges[&owner].values().map(|edge| edge.editor.clone()).collect();
            assert!(tree.cell_edges[&owner].values().all(|edge| edge.state == State::Idle));
            for cell in [(3, value), (4, default), (5, value), (5, default), (7, value), (7, default)] {
                assert!(tree.cell_edges[&owner].contains_key(&cell), "actual mixed Value/Default resident {cell:?}");
            }
            let body_rect = tree.get_absolute_paint_rect(body).unwrap();
            let row_height = hts.borrow().row_height();
            let slots: Vec<_> = hts.borrow().column_layout().header_slots().collect();
            let separator_x = |index: usize| snap_to_physical(body_rect.x + slots[index].x + slots[index].width - 1.0, scale);
            let row_y = |row: u64| snap_to_physical(body_rect.y, scale) + (row - 1) as f32 * row_height;
            let body_strokes = |frames: &RetainedSceneTestHarness| rectangles(&frames.local_fragment(owner).unwrap());
            let check_bands = |rects: &[crate::core::scene::RectNode]| {
                for row in [1, 6, 9] {
                    for index in 0..2 {
                        assert!(
                            !rects.iter().any(|r| r.z_index >= LAYER_CONTENT + 1
                                && r.rect.width <= 4.0
                                && r.rect.x <= separator_x(index) + 1.0
                                && r.rect.right() > separator_x(index)
                                && r.rect.y < row_y(row) + row_height * 0.5
                                && r.rect.bottom() > row_y(row) + row_height * 0.5),
                            "uninterrupted band {row}"
                        );
                    }
                }
            };
            let initial_rects = body_strokes(&frames);
            assert!(!initial_rects.iter().any(|r| r.z_index == LAYER_FOCUS + 1), "residency emits no neutral exterior or horizontal box");
            check_bands(&initial_rects);
            for row in [2, 3, 4, 5, 7, 8, 10] {
                for index in 0..2 {
                    let y = row_y(row) + row_height * 0.5;
                    let edges: Vec<_> = initial_rects
                        .iter()
                        .filter(|r| {
                            r.z_index >= LAYER_CONTENT + 1
                                && r.rect.width <= 4.0
                                && (r.rect.x - separator_x(index)).abs() < 2.0
                                && r.rect.y <= y
                                && r.rect.bottom() > y
                        })
                        .collect();
                    assert_eq!(edges.len(), 1, "one neutral interval row={row} boundary={index}");
                    assert_eq!((edges[0].rect.x, edges[0].rect.width, edges[0].color), (separator_x(index), 1.0, theme.colors.borders.subtle.into()));
                }
            }
            let read = |renderer: &mut WgpuRenderer, frame: &crate::core::app::RetainedSceneTestFrame, stage: &str| {
                assert!(frame.scene_built && !frame.scene_root.is_empty(), "read an actual committed scene at {stage}");
                let mut builder = SceneBuilder::with_scale_factor(scale);
                builder.set_clear_color(theme.colors.surfaces.base0.into());
                builder.push_retained_fragment(frame.scene_root.clone().into());
                let plan = DrawPlanBuilder::new()
                    .build_multi(&HashMap::from([(surface, builder.build())]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                    .unwrap();
                let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("PE grid Compile");
                let rgba = read_compiled_surface(renderer, &compiled, surface).expect("actual PE GPU pixels");
                let mut ppm = format!("P6\n{} {}\n255\n", (640.0 * scale) as u32, (300.0 * scale) as u32).into_bytes();
                for pixel in rgba.chunks_exact(4) {
                    ppm.extend_from_slice(&pixel[..3]);
                }
                std::fs::write(artifact.join(format!("{}-{scale}x-{stage}.ppm", if dark { "dark" } else { "light" })), ppm).unwrap();
                rgba
            };
            let rgba = read(&mut renderer, &initial, "neutral");
            let pixel = |rgba: &[u8], x: f32, y: f32| pixel_at(rgba, (640.0 * scale) as u32, (x * scale).floor() as u32, (y * scale).floor() as u32);
            if dark {
                let header = tree.get_absolute_paint_rect(view).unwrap();
                assert!((header.y - top).abs() < 0.001 && (header.y * scale).fract() > 0.0);
                let local = frames.local_fragment(tree.node(view).unwrap().id).unwrap();
                let strokes = rectangles(&local);
                for (row, rgb) in [(1, [0x2c, 0x2e, 0x30]), (2, [0x3d, 0x3f, 0x42])] {
                    assert!(
                        strokes.iter().any(|r| r.rect.width == header.width
                            && (r.rect.y * scale - row as f32).abs() < 0.001
                            && (r.rect.height * scale - 1.0).abs() < 0.001)
                    );
                    assert_eq!(pixel(&rgba, 8.0, (row as f32 + 0.5) / scale)[..3], rgb);
                }
            }
            for index in 0..2 {
                assert_ne!(
                    pixel(&rgba, separator_x(index) + 0.5 / scale, row_y(2) + row_height * 0.5),
                    pixel(&rgba, separator_x(index) - 2.0, row_y(2) + row_height * 0.5),
                    "actual ordinary separator differs from its adjacent fill"
                );
                for offset in -3..=4 {
                    let x = separator_x(index) + offset as f32 / scale;
                    let ordinary = pixel(&rgba, x, row_y(2) + row_height * 0.5);
                    for row in [3, 4, 5, 7, 8, 10] {
                        assert_eq!(
                            pixel(&rgba, x, row_y(row) + row_height * 0.5),
                            ordinary,
                            "neutral GPU coverage row={row} boundary={index} offset={offset} scale={scale} dark={dark}"
                        );
                    }
                }
                for row in [1, 6, 9] {
                    let y = row_y(row) + row_height * 0.5;
                    // The stock band uses gradient.wgsl's screen-pixel dither,
                    // bounded to an encoded half-step at each position. The
                    // exact scene assertion above forbids any separator here.
                    assert!(
                        pixel(&rgba, separator_x(index), y)
                            .iter()
                            .zip(pixel(&rgba, separator_x(index) + 4.0, y))
                            .all(|(a, b)| a.abs_diff(b) <= 1),
                        "band pixels cross the ordinary separator within its actual gradient dither"
                    );
                }
            }
            for row in [2, 3, 4, 5, 7, 8, 10] {
                for slot in &slots[1..] {
                    let x = body_rect.x + slot.x + slot.width - 12.0;
                    let fill = pixel(&rgba, x, row_y(row) + row_height * 0.5);
                    for y in [row_y(row) + 0.5 / scale, row_y(row) + row_height - 0.5 / scale] {
                        assert_eq!(pixel(&rgba, x, y), fill, "actual neutral GPU cell has no horizontal box at row={row}");
                    }
                }
            }
            // Actual mounted Checkbox hover and focus, followed by a real
            // column hover. The consumer resolves only the coincident side.
            let checkbox = tree.find_by_id(tree.cell_edges[&owner][&(3, value)].editor.owner()).unwrap();
            let checkbox_rect = tree.get_absolute_paint_rect(checkbox).unwrap();
            let point = checkbox_rect.center();
            move_to(&mut tree, &mut text, &mut domains, &mut router, point, PointerButtonsState::default());
            let hovered = render(&mut tree, &mut frames, &mut text, &domains);
            assert_eq!(tree.cell_edges[&owner][&(3, value)].state, State::Hovered);
            read(&mut renderer, &hovered, "cell-hover");
            press(&mut tree, &mut text, &mut domains, &mut router, point, 1);
            release(&mut tree, &mut text, &mut domains, &mut router, point);
            let focused = render(&mut tree, &mut frames, &mut text, &domains);
            assert_eq!(domains.primary_state().focus_manager.focused(), Some(tree.node(checkbox).unwrap().id));
            assert_eq!(tree.cell_edges[&owner][&(3, value)].state, State::Focused);
            read(&mut renderer, &focused, "cell-focus");
            let header_point = Point::new(separator_x(1), body_rect.y - 12.0);
            move_to(&mut tree, &mut text, &mut domains, &mut router, header_point, PointerButtonsState::default());
            let column_hover = render(&mut tree, &mut frames, &mut text, &domains);
            assert!(
                rectangles(&frames.local_fragment(tree.node(view).unwrap().id).unwrap())
                    .iter()
                    .any(|r| r.rect.x == separator_x(1) && r.rect.width == 2.0 && r.color == theme.colors.borders.default.into()),
                "actual column hover reaches its header owner"
            );
            let rects = body_strokes(&frames);
            let check_edge = |rects: &[crate::core::scene::RectNode], row: u64, index: usize, color: crate::core::paint::Color, width: f32| {
                let y = row_y(row) + row_height * 0.5;
                let candidates: Vec<_> = rects
                    .iter()
                    .filter(|r| {
                        r.z_index >= LAYER_CONTENT + 1
                            && r.rect.width <= 4.0
                            && (r.rect.x - separator_x(index)).abs() < 2.0
                            && r.rect.y <= y
                            && r.rect.bottom() > y
                    })
                    .collect();
                assert_eq!(candidates.len(), 1, "one resolved vertical edge row={row} boundary={index}: {candidates:?}");
                assert_eq!((candidates[0].rect.x, candidates[0].rect.width, candidates[0].color), (separator_x(index), width, color.into()));
            };
            check_edge(
                &rects,
                3,
                1,
                theme.input_chrome(State::Focused).chrome.border_color,
                (theme.input_chrome(State::Focused).chrome.border_width * scale).round().max(1.0) / scale,
            );
            check_edge(&rects, 5, 1, theme.colors.borders.default, 2.0);
            check_bands(&rects);
            read(&mut renderer, &column_hover, "column-hover-focused");
            // Real DoubleClick starts the original TextField edit session.
            let field_point = Point::new(body_rect.x + slots[1].x + 30.0, row_y(2) + row_height * 0.5);
            for count in [1, 2] {
                press(&mut tree, &mut text, &mut domains, &mut router, field_point, count);
                release(&mut tree, &mut text, &mut domains, &mut router, field_point);
            }
            render(&mut tree, &mut frames, &mut text, &domains);
            crate::core::app::apply_deferred_focus_requests(&mut tree, &mut router, domains.primary_state_mut(), &mut text);
            render(&mut tree, &mut frames, &mut text, &domains);
            let field_owner = tree.cell_edges[&owner][&(2, value)].editor.owner();
            let field = tree.find_by_id(field_owner).unwrap();
            assert!(tree.node(field).unwrap().widget.as_any().is::<TextField>());
            assert_eq!(tree.cell_edges[&owner][&(2, value)].state, State::Captured);
            move_to(&mut tree, &mut text, &mut domains, &mut router, header_point, PointerButtonsState::default());
            let captured = render(&mut tree, &mut frames, &mut text, &domains);
            let rects = body_strokes(&frames);
            check_edge(
                &rects,
                2,
                1,
                theme.input_chrome(State::Captured).chrome.border_color,
                (theme.input_chrome(State::Captured).chrome.border_width * scale).round().max(1.0) / scale,
            );
            assert!(
                rects
                    .iter()
                    .any(|r| r.z_index == LAYER_FOCUS + 1 && r.rect.width > 20.0 && r.rect.height <= 3.0 && (r.rect.y - row_y(2)).abs() < 0.001),
                "genuine captured horizontal cue remains"
            );
            read(&mut renderer, &captured, "captured-column-hover");
            // The real resize owner retains its ordinary 2 logical px cue.
            press(&mut tree, &mut text, &mut domains, &mut router, header_point, 1);
            let active = render(&mut tree, &mut frames, &mut text, &domains);
            let rects = body_strokes(&frames);
            for row in [2, 3, 4, 5, 7, 8, 10] {
                check_edge(&rects, row, 1, theme.colors.borders.focus, 2.0);
            }
            check_bands(&rects);
            read(&mut renderer, &active, "active-resize");
            let dragged = Point::new(header_point.x + 12.0, header_point.y);
            move_to(
                &mut tree,
                &mut text,
                &mut domains,
                &mut router,
                dragged,
                PointerButtonsState {
                    primary: true,
                    ..Default::default()
                },
            );
            render(&mut tree, &mut frames, &mut text, &domains);
            release(&mut tree, &mut text, &mut domains, &mut router, dragged);
            render(&mut tree, &mut frames, &mut text, &domains);
            render(&mut tree, &mut frames, &mut text, &domains);
            assert!(
                mounts
                    .iter()
                    .all(|mount| mount.is_live() && tree.concrete_mount(mount.owner()).as_ref() == Some(mount)),
                "resize and original commits retain real Boolean identity"
            );
            let prior = frames.local_fragment(owner).unwrap();
            render(&mut tree, &mut frames, &mut text, &domains);
            assert!(Arc::ptr_eq(&prior, &frames.local_fragment(owner).unwrap()), "equal prepared facts reuse the PE fragment");
            tree.node_mut(scroll)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<ScrollArea>()
                .unwrap()
                .scroll_to(0.0, 13.25);
            tree.mark_layout_dirty(scroll);
            let scrolled = render(&mut tree, &mut frames, &mut text, &domains);
            read(&mut renderer, &scrolled, "scrolled");
            receipts.push(serde_json::json!({"theme":if dark {"Dark"} else {"Light"},"scale":scale,"backend":"Metal","resident_mounts":mounts.len(),"neutral_logical_width":1,"horizontal_neutral_edges":0,"focus_capture_hover_resize":"actual routed","retained":true}));
        }
    }
    std::fs::write(artifact.join("receipts.json"), serde_json::to_vec_pretty(&receipts).unwrap()).unwrap();
    println!("PropertyEditor grid evidence: {}", artifact.display());
}

#[test]
fn property_editor_listview_preservation_actual_metal() {
    let artifact = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/evidence/hal391/property-grid-listview-20261212");
    std::fs::create_dir_all(&artifact).unwrap();
    for scale in [1.0, 2.0, 1.5, 1.25] {
        for dark in [false, true] {
            let theme = if dark {
                Theme::dark_with_density(DensityMode::Regular)
            } else {
                Theme::light_with_density(DensityMode::Regular)
            };
            let (mut renderer, compositor, surface) = setup_with_size_and_scale(360, 144, scale).expect("actual Metal required");
            assert_eq!(renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
            let mut list = ListView::new(Rows((1..=4).map(RowId::from_raw).collect()));
            for (id, title, width) in [(1, "", 24.0), (2, "Task", 180.0), (3, "Priority", 156.0)] {
                list.add_column_raw(title, Column::with_id(ColumnId::from_raw(id), width).with_min_width(width).with_max_width(width));
            }
            list.set_column_combo_options(ColumnId::from_raw(3), vec![("Normal".into(), "Normal".into())]);
            let scroll = list.take_body_scroll_area();
            let body = list.create_body_widget();
            let footer = list.create_footer_widget();
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column()), None, 0);
            let list = tree.add_child(root, Box::new(list), None, 0);
            let scroll = tree.add_child(list, Box::new(scroll), None, 0);
            let body = tree.add_child(scroll, Box::new(body), None, 0);
            tree.node_mut(scroll)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<ScrollArea>()
                .unwrap()
                .wire_content(body);
            tree.add_child(list, Box::new(footer), None, 0);
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let icons = builtin_registry();
            let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            let mut committed = None;
            for attempt in 0..4 {
                tree.process_composite_choice_work(&mut router, domains.primary_state_mut(), &mut text, 0);
                let frame = frames.frame_with_appearance(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(360.0, 144.0)),
                    &theme,
                    &mut text,
                    &icons,
                    &domains,
                    WindowId::PRIMARY,
                );
                let pending = frame.needs_next_frame || tree.has_pending_composite_choice_work();
                if frame.scene_built {
                    committed = Some(frame);
                }
                if !pending {
                    break;
                }
                assert!(attempt < 3, "actual ListView resident work settles");
            }
            let frame = committed.expect("retain the last actual scene, including across an unchanged settling frame");
            assert!(!frame.scene_root.is_empty());
            let projection = &tree.list_view_cell_edges[&tree.node(body).unwrap().id];
            assert!(projection.declaration.header.is_live() && projection.declaration.body.is_live() && projection.declaration.scroll.is_live());
            assert_eq!(projection.scale_factor, scale);
            let span = projection.spans.first().expect("actual header/body common edge");
            let boundary = projection.boundary.unwrap();
            let body_rects = rectangles(&frames.local_fragment(tree.node(body).unwrap().id).unwrap());
            let bool_cell = projection
                .allocations
                .iter()
                .find(|a| a.row == 1 && a.column == ColumnId::from_raw(1))
                .unwrap()
                .rect;
            assert!(
                body_rects.iter().any(|r| r.z_index == crate::core::paint::LAYER_FOCUS + 1
                    && (r.rect.width * scale - 1.0).abs() < 0.0001
                    && (r.rect.right() - bool_cell.right()).abs() < 0.0001
                    && r.rect.y < bool_cell.center().y
                    && r.rect.bottom() > bool_cell.center().y),
                "ListView retains its physical-pixel shared vertical edge"
            );
            let mut builder = SceneBuilder::with_scale_factor(scale);
            builder.set_clear_color(theme.colors.surfaces.base0.into());
            builder.push_retained_fragment(frame.scene_root.into());
            let plan = DrawPlanBuilder::new()
                .build_multi(&HashMap::from([(surface, builder.build())]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                .unwrap();
            let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("actual ListView preservation Compile");
            let rgba = read_compiled_surface(&renderer, &compiled, surface).unwrap();
            let x = (((span.start + span.end) * 0.5) * scale).floor() as u32;
            let y = (boundary * scale).round() as u32;
            let before = pixel_at(&rgba, (360.0 * scale) as u32, x, y - 1);
            let after = pixel_at(&rgba, (360.0 * scale) as u32, x, y + 1);
            assert_ne!(before, after, "actual header stroke differs from the body fill");
            assert_eq!(pixel_at(&rgba, (360.0 * scale) as u32, x, y), after, "no second parallel body stroke");
            let mut ppm = format!("P6\n{} {}\n255\n", (360.0 * scale) as u32, (144.0 * scale) as u32).into_bytes();
            for pixel in rgba.chunks_exact(4) {
                ppm.extend_from_slice(&pixel[..3]);
            }
            std::fs::write(artifact.join(format!("{}-{scale}x.ppm", if dark { "dark" } else { "light" })), ppm).unwrap();
        }
    }
}

struct Rows(Vec<RowId>);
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
    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        ValueState::Ready(match column.raw() {
            1 => CellValue::Bool(row.raw() % 2 == 0),
            3 => CellValue::String("Normal".into()),
            4 => CellValue::DateTime(crate::model::date_time::DateTimeSelection::Date(crate::model::date_value::DateValue {
                year:  2026,
                month: 11,
                day:   30,
            })),
            _ => CellValue::String(format!("Task {}", row.raw())),
        })
    }
    fn capabilities(&self, row: RowId, column: ColumnId) -> CellCapabilities {
        let editable = column.raw() != 2 && !(column.raw() == 4 && row.raw() % 2 == 0);
        CellCapabilities {
            editable,
            committable: editable,
            ..Default::default()
        }
    }
    fn date_time_cell_presentation(&self, row: RowId, _: ColumnId) -> Option<crate::engines::cell_source::DateTimeCellPresentation> {
        let done = row.raw() % 2 == 0;
        Some(crate::engines::cell_source::DateTimeCellPresentation {
            caption:  if done { "Completed" } else { "Today" }.into(),
            severity: crate::engines::cell_source::Severity::Neutral,
            subdued:  done,
        })
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        Vec::new()
    }
}
fn rectangles(nodes: &[SceneNode]) -> Vec<crate::core::scene::RectNode> {
    nodes
        .iter()
        .flat_map(|node| match node {
            SceneNode::Rect(rect) => vec![rect.clone()],
            SceneNode::RetainedFragment(n) => rectangles(&n.children),
            SceneNode::Clip(n) => rectangles(&n.children),
            SceneNode::Scroll(n) => rectangles(&n.children),
            SceneNode::Layer(n) => rectangles(&n.children),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn listview_neutral_resident_row_hover_actual_metal_and_retained_invalidation() {
    use crate::{
        core::text_engine::TextEngine,
        engines::cell_source::{DateTimeCellPresentation, Severity},
        model::{date_time::DateTimeSelection, date_value::DateValue},
        platform::font_manager::DesktopFont,
    };
    struct HoverRows {
        ids:       [RowId; 3],
        completed: Rc<std::cell::RefCell<[bool; 3]>>,
        events:    Rc<std::cell::RefCell<Vec<DataInvalidationEvent>>>,
    }
    fn texts(nodes: &[SceneNode]) -> Vec<crate::core::scene::TextNode> {
        nodes
            .iter()
            .flat_map(|node| match node {
                SceneNode::Text(text) => vec![text.clone()],
                SceneNode::RetainedFragment(node) => texts(&node.children),
                SceneNode::Clip(node) => texts(&node.children),
                SceneNode::Scroll(node) => texts(&node.children),
                SceneNode::Layer(node) => texts(&node.children),
                _ => Vec::new(),
            })
            .collect()
    }
    impl DataSource for HoverRows {
        fn row_ids(&self) -> &[RowId] {
            &self.ids
        }
        fn extent(&self) -> Extent {
            Extent::Exact(3)
        }
        fn mode(&self) -> UniverseMode {
            UniverseMode::Snapshot
        }
        fn read_cell(&self, row: RowId, col: ColumnId) -> ValueState<CellValue> {
            ValueState::Ready(match col.raw() {
                1 => CellValue::Bool(self.completed.borrow()[row.raw() as usize - 1]),
                3 => CellValue::String("Normal".into()),
                4 => CellValue::DateTime(DateTimeSelection::Date(DateValue {
                    year:  2026,
                    month: 11,
                    day:   29,
                })),
                _ => CellValue::String(format!("Task {}", row.raw())),
            })
        }
        fn capabilities(&self, row: RowId, col: ColumnId) -> CellCapabilities {
            let edit = col.raw() != 2 && !(col.raw() == 4 && self.completed.borrow()[row.raw() as usize - 1]);
            CellCapabilities {
                editable: edit,
                committable: edit,
                ..Default::default()
            }
        }
        fn date_time_cell_presentation(&self, row: RowId, _: ColumnId) -> Option<DateTimeCellPresentation> {
            let completed = self.completed.borrow()[row.raw() as usize - 1];
            Some(DateTimeCellPresentation {
                caption:  if completed { "Completed" } else { "Today" }.into(),
                severity: Severity::Neutral,
                subdued:  completed,
            })
        }
        fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
            std::mem::take(&mut self.events.borrow_mut())
        }
    }
    let artifact = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/evidence/hal391/row-hover");
    std::fs::create_dir_all(&artifact).unwrap();
    for dark in [false, true] {
        let scale = 2.0;
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(480, 100, scale).expect("actual Metal required");
        assert_eq!(renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
        let theme = if dark {
            Theme::dark_with_density(DensityMode::Regular)
        } else {
            Theme::light_with_density(DensityMode::Regular)
        };
        let completed = Rc::new(std::cell::RefCell::new([false, true, true]));
        let events = Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut list = ListView::new(HoverRows {
            ids:       [RowId::from_raw(1), RowId::from_raw(2), RowId::from_raw(3)],
            completed: completed.clone(),
            events:    events.clone(),
        });
        for (id, title, width) in [(1, "", 24.0), (2, "Task", 190.0), (3, "Priority", 110.0), (4, "Due", 156.0)] {
            list.add_column_raw(title, Column::with_id(ColumnId::from_raw(id), width).with_min_width(width).with_max_width(width));
        }
        list.set_column_combo_options(ColumnId::from_raw(3), vec![("Normal".into(), "Normal".into())]);
        let scroll = list.take_body_scroll_area();
        let body = list.create_body_widget();
        let footer = list.create_footer_widget();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let list = tree.add_child(root, Box::new(list), None, 0);
        let scroll = tree.add_child(list, Box::new(scroll), None, 0);
        let body = tree.add_child(scroll, Box::new(body), None, 0);
        tree.node_mut(scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);
        tree.add_child(list, Box::new(footer), None, 0);
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let icons = builtin_registry();
        // A quiet retained frame publishes no scene. As in the App, keep
        // the most recent publication, including those from resident setup.
        let published = std::cell::RefCell::new(None::<std::sync::Arc<[SceneNode]>>);
        let publish = |frame: crate::core::app::RetainedSceneTestFrame| {
            if frame.scene_built {
                assert!(!frame.scene_root.is_empty());
                published.replace(Some(frame.scene_root.into()));
            } else {
                assert!(!frame.visual_changed && frame.scene_root.is_empty());
            }
        };
        let render = |tree: &mut WidgetTree,
                      text: &mut FontManagerTextEngine,
                      frames: &mut RetainedSceneTestHarness,
                      domains: &InteractionDomains,
                      renderer: &mut WgpuRenderer,
                      stage: &str| {
            let frame = frames.frame_with_appearance(tree, root, Constraints::tight(Size::new(480.0, 100.0)), &theme, text, &icons, domains, WindowId::PRIMARY);
            publish(frame);
            let scene = published.borrow().as_ref().expect("initial ListView publication").clone();
            if stage == "resting" {
                let body_rect = tree.get_absolute_paint_rect(body).unwrap();
                let size = theme.typography.font_size;
                let catalog = text.font_face_catalog().unwrap();
                let regular = catalog.desktop_binding(DesktopFont::Regular, Default::default()).unwrap();
                let medium = catalog.desktop_binding(DesktopFont::Medium, Default::default()).unwrap();
                let (body_metrics, value_metrics) = { (text.metrics_bound_text(size, &regular).unwrap(), text.metrics_bound_text(size, &medium).unwrap()) };
                let nodes = texts(&scene);
                for row in 0..3 {
                    let caption = if row == 0 { "Today" } else { "Completed" };
                    let y = body_rect.y + row as f32 * 24.0;
                    let node = nodes
                        .iter()
                        .find(|node| node.text == caption && node.position.y >= y && node.position.y < y + 24.0)
                        .unwrap();
                    let expected_y = y + crate::core::text_engine::compute_control_text_baseline_y(
                        24.0,
                        value_metrics.ascent,
                        value_metrics.descent,
                        theme.typography.baseline_offset,
                    ) - value_metrics.ascent;
                    assert!((node.position.y - expected_y).abs() < 0.001, "{caption}: exact admitted control baseline");
                    assert_eq!(node.binding.as_ref().unwrap().face().font_id(), medium.face().font_id());
                    for label in [format!("Task {}", row + 1), "Normal".into()] {
                        let peer = nodes
                            .iter()
                            .find(|node| node.text == label && node.position.y >= y && node.position.y < y + 24.0)
                            .unwrap();
                        assert!(
                            (peer.position.y + body_metrics.ascent - node.position.y - value_metrics.ascent).abs() < 0.001,
                            "{label} and {caption}: one baseline for static and resident cell captions"
                        );
                        if dark {
                            assert_eq!(peer.binding.as_ref().unwrap().face().font_id(), regular.face().font_id());
                        }
                    }
                    let inset = 8.0;
                    assert!((node.position.x - (body_rect.x + 324.0 + inset)).abs() < 0.001, "{caption}: integrated trigger leading inset");
                }
            }
            let mut builder = SceneBuilder::new();
            builder.set_clear_color(theme.colors.surfaces.base0.into());
            builder.push_retained_fragment(scene);
            let plan = DrawPlanBuilder::new()
                .build_multi(&HashMap::from([(surface, builder.build())]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                .unwrap();
            let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("row hover Compile");
            let pixels = read_compiled_surface(renderer, &compiled, surface).unwrap();
            std::fs::write(artifact.join(format!("{dark}-{stage}.rgba")), &pixels).unwrap();
            pixels
        };
        for attempt in 0..4 {
            if tree.has_pending_composite_choice_work() {
                tree.process_composite_choice_work(&mut router, domains.primary_state_mut(), &mut text, 0);
            }
            let frame = frames.frame_with_appearance(
                &mut tree,
                root,
                Constraints::tight(Size::new(480.0, 100.0)),
                &theme,
                &mut text,
                &icons,
                &domains,
                WindowId::PRIMARY,
            );
            let settled = !frame.needs_next_frame && !tree.has_pending_composite_choice_work();
            publish(frame);
            if settled {
                break;
            }
            assert!(attempt < 3, "initial resident work and geometry must settle");
        }
        let resting = render(&mut tree, &mut text, &mut frames, &domains, &mut renderer, "resting");
        let mounts = tree.children(body);
        assert_eq!(mounts.iter().filter(|id| tree.node(**id).unwrap().widget.as_any().is::<ComboBox>()).count(), 3);
        assert_eq!(
            mounts
                .iter()
                .filter(|id| tree
                    .node(**id)
                    .unwrap()
                    .widget
                    .as_any()
                    .is::<crate::widgets::date_time_picker::DateTimePicker>())
                .count(),
            1
        );
        assert!(tree.list_view_cell_edges.contains_key(&tree.widget_id_for_node(body).unwrap()), "actual nested ListView/ScrollArea/body handoff is prepared");
        assert_eq!(tree.list_view_cell_edges[&tree.widget_id_for_node(body).unwrap()].display_only_dates.len(), 2);
        let rect = tree.get_absolute_paint_rect(body).unwrap();
        let pixel = |pixels: &[u8], x: f32, y: f32| {
            let offset = ((y * scale).floor() as usize * 960 + (x * scale).floor() as usize) * 4;
            [pixels[offset], pixels[offset + 1], pixels[offset + 2]]
        };
        let mut date_idle_edge = None;
        for (row, x, stage) in [
            (0, 50.0, "task"),
            (0, 240.0, "choice"),
            (0, 350.0, "date"),
            (0, 12.0, "bool"),
            (1, 240.0, "completed-choice-first"),
            (1, 50.0, "completed-task"),
            (1, 350.0, "completed-due"),
            (0, 350.0, "resident-date-last"),
        ] {
            router.route_input_event(
                &mut tree,
                FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time:      web_time::Instant::now(),
                    pos:       Point::new(rect.x + x, rect.y + row as f32 * 24.0 + 12.0),
                    delta:     (0.0, 0.0),
                    device:    PointerDevice::Mouse,
                    buttons:   Default::default(),
                },
                Some(root),
                &mut text,
                None,
                domains.primary_state_mut(),
                &mut BindingRegistry::new(),
            );
            let pixels = render(&mut tree, &mut text, &mut frames, &domains, &mut renderer, stage);
            let y = rect.y + row as f32 * 24.0 + 3.0;
            let band = pixel(&pixels, rect.x + 34.0, y);
            let body_owner = tree.widget_id_for_node(body).unwrap();
            if stage == "task" {
                date_idle_edge = Some(pixel(&pixels, rect.x + 323.75, rect.y + 12.0));
                assert_eq!(tree.cell_edges[&body_owner][&(1, ColumnId::from_raw(4))].state, crate::core::theme::ControlChromeState::Idle);
            } else if stage == "date" {
                assert_eq!(tree.cell_edges[&body_owner][&(1, ColumnId::from_raw(4))].state, crate::core::theme::ControlChromeState::Hovered);
                assert_ne!(
                    date_idle_edge.unwrap(),
                    pixel(&pixels, rect.x + 323.75, rect.y + 12.0),
                    "real Date cell local hover changes the shared edge pixels"
                );
            }
            let facts = format!(
                "rows={:?}; row_hover={:?}; edges={:?}",
                tree.list_view_cell_edges[&body_owner]
                    .allocations
                    .iter()
                    .map(|a| (a.row, a.column.raw(), a.row_hovered, a.selected))
                    .collect::<Vec<_>>(),
                tree.list_view_cell_edges[&body_owner].row_hovered_editors.keys().collect::<Vec<_>>(),
                tree.cell_edges[&body_owner]
                    .iter()
                    .map(|(key, e)| (key.0, key.1.raw(), e.editor.owner(), e.state))
                    .collect::<Vec<_>>()
            );
            std::fs::write(artifact.join(format!("{dark}-{stage}-facts.txt")), &facts).unwrap();
            assert_eq!(pixel(&pixels, rect.x + 222.0, y), band, "{dark}/{stage}: Choice neutral face; {facts}");
            assert_eq!(pixel(&pixels, rect.x + 332.0, y), band, "{dark}/{stage}: Due neutral face");
            assert_eq!(tree.children(body), mounts, "row hover must not remount editors");
            assert!(!tree.node(body).unwrap().dirty_layout);
            if row == 0 {
                assert_ne!(pixel(&resting, rect.x + 222.0, y), band);
            }
        }
        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerMove {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       Point::new(479.0, 99.0),
                delta:     (0.0, 0.0),
                device:    PointerDevice::Mouse,
                buttons:   Default::default(),
            },
            Some(root),
            &mut text,
            None,
            domains.primary_state_mut(),
            &mut BindingRegistry::new(),
        );
        render(&mut tree, &mut text, &mut frames, &domains, &mut renderer, "leave");
        assert_eq!(tree.children(body), mounts);
        let owner = tree.widget_id_for_node(body).unwrap();
        assert!(tree.list_view_cell_edges[&owner].row_hovered_editors.is_empty());
        let choice = *mounts.iter().find(|id| tree.node(**id).unwrap().widget.as_any().is::<ComboBox>()).unwrap();
        let choice_owner = tree.widget_id_for_node(choice).unwrap();
        let choice_rect = tree.get_absolute_paint_rect(choice).unwrap();
        let position = Point::new(choice_rect.right() - 8.0, choice_rect.y + 12.0);
        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerMove {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       position,
                delta:     (0.0, 0.0),
                device:    PointerDevice::Mouse,
                buttons:   Default::default(),
            },
            Some(root),
            &mut text,
            None,
            domains.primary_state_mut(),
            &mut BindingRegistry::new(),
        );
        tree.node_mut(choice)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ComboBox>()
            .unwrap()
            .apply_availability_policy(false);
        tree.mark_paint_dirty(choice);
        render(&mut tree, &mut text, &mut frames, &domains, &mut renderer, "disabled-choice");
        assert!(!tree.list_view_cell_edges[&owner].row_hovered_editors.contains_key(&choice_owner));
        tree.node_mut(choice)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ComboBox>()
            .unwrap()
            .apply_availability_policy(true);
        tree.mark_paint_dirty(choice);
        render(&mut tree, &mut text, &mut frames, &domains, &mut renderer, "enabled-choice");
        for event in [
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        web_time::Instant::now(),
                pos:         position,
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       position,
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            },
        ] {
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut BindingRegistry::new());
        }
        render(&mut tree, &mut text, &mut frames, &domains, &mut renderer, "captured-choice");
        assert_eq!(tree.cell_edges[&owner][&(1, ColumnId::from_raw(3))].state, crate::core::theme::ControlChromeState::Captured);
        assert!(!tree.list_view_cell_edges[&owner].row_hovered_editors.contains_key(&choice_owner));
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::RELEASE_CAPTURE,
            Some(root),
            domains.primary_state_mut(),
            &mut text,
            None
        ));
        let position = Point::new(rect.x + 50.0, rect.y + 12.0);
        for event in [
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        web_time::Instant::now(),
                pos:         position,
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       position,
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            },
        ] {
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut BindingRegistry::new());
        }
        render(&mut tree, &mut text, &mut frames, &domains, &mut renderer, "selected-row");
        assert!(tree.list_view_cell_edges[&owner].allocations.iter().any(|a| a.row == 1 && a.selected));
        assert!(tree.list_view_cell_edges[&owner].row_hovered_editors.is_empty());
        assert_eq!(tree.children(body), mounts);
        let date = *mounts
            .iter()
            .find(|id| {
                tree.node(**id)
                    .unwrap()
                    .widget
                    .as_any()
                    .is::<crate::widgets::date_time_picker::DateTimePicker>()
            })
            .unwrap();
        let date_owner = tree.widget_id_for_node(date).unwrap();
        let date_mount = tree.concrete_mount(date_owner).unwrap();
        let date_rect = tree.get_absolute_paint_rect(date).unwrap();
        let original_date = tree
            .node(date)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<crate::widgets::date_time_picker::DateTimePicker>()
            .unwrap()
            .value();
        let position = Point::new(date_rect.right() - 8.0, date_rect.y + 12.0);
        for event in [
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        web_time::Instant::now(),
                pos:         position,
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       position,
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            },
        ] {
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut BindingRegistry::new());
        }
        render(&mut tree, &mut text, &mut frames, &domains, &mut renderer, "date-popup-before-complete");
        assert_eq!(tree.cell_edges[&owner][&(1, ColumnId::from_raw(4))].state, crate::core::theme::ControlChromeState::Captured);
        for value in [true, false] {
            completed.borrow_mut()[0] = value;
            events.borrow_mut().push(DataInvalidationEvent::CellsInvalidated {
                rows:    vec![RowId::from_raw(1)],
                columns: crate::widgets::tabular_view::data_adapter::ColumnInvalidationScope::All,
            });
            tree.node_mut(list)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<ListView<HoverRows>>()
                .unwrap()
                .refresh_visible_cells();
            tree.mark_layout_dirty(list);
            for attempt in 0..4 {
                if tree.has_pending_composite_choice_work() {
                    tree.process_composite_choice_work(&mut router, domains.primary_state_mut(), &mut text, 0);
                }
                let frame = frames.frame_with_appearance(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(480.0, 100.0)),
                    &theme,
                    &mut text,
                    &icons,
                    &domains,
                    WindowId::PRIMARY,
                );
                let settled = !frame.needs_next_frame && !tree.has_pending_composite_choice_work();
                publish(frame);
                if settled {
                    break;
                }
                assert!(attempt < 3, "date policy resident work and geometry must settle");
            }
            render(&mut tree, &mut text, &mut frames, &domains, &mut renderer, if value { "completed-policy" } else { "reopened-policy" });
            let dates: Vec<_> = tree
                .children(body)
                .into_iter()
                .filter(|id| tree.node(*id).unwrap().resident_cell_host == crate::core::widget_tree::ResidentCellHost::DateTime { ready: true })
                .collect();
            assert!(date_mount.is_live(), "HAL189 retains the exact non-ready resident identity");
            if value {
                assert!(dates.is_empty());
                assert!(
                    !tree
                        .node(date)
                        .unwrap()
                        .widget
                        .as_any()
                        .downcast_ref::<crate::widgets::date_time_picker::DateTimePicker>()
                        .unwrap()
                        .window_popup_open()
                );
                assert_eq!(tree.list_view_cell_edges[&owner].display_only_dates.len(), 3);
                assert!(tree.hit_test(position.x, position.y).is_none_or(|hit| hit.widget_id != date_owner));
                assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
            } else {
                assert_eq!(dates.len(), 1);
                assert_eq!(tree.concrete_mount(tree.widget_id_for_node(dates[0]).unwrap()).as_ref(), Some(&date_mount));
                assert_eq!(
                    tree.node(dates[0])
                        .unwrap()
                        .widget
                        .as_any()
                        .downcast_ref::<crate::widgets::date_time_picker::DateTimePicker>()
                        .unwrap()
                        .value(),
                    original_date
                );
                assert_eq!(tree.list_view_cell_edges[&owner].display_only_dates.len(), 2);
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn listview_row_cursor_shared_editor_edges_actual_metal() {
    use crate::core::theme::ControlChromeState as State;
    const WIDTH: u32 = 480;
    const HEIGHT: u32 = 112;
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/evidence/hal391/row-cursor/{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let mut interrupted = Vec::new();
    for scale in [1.0, 2.0] {
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(WIDTH, HEIGHT, scale).expect("real Metal required");
        assert_eq!(renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
        let mut theme = Theme::light_with_density(DensityMode::Regular);
        theme.colors.borders.focus = crate::core::paint::Color::from_hex(0x2563B8);
        let row_rgb = [0x25, 0x63, 0xb8];
        let capture = theme.focus_ring.capture_color;
        let capture_rgb = [capture.r, capture.g, capture.b].map(|c| (crate::core::scene::linear_to_srgb(c) * 255.0).round() as u8);
        assert_ne!(row_rgb, capture_rgb);
        let mut list = ListView::new(Rows((1..=3).map(RowId::from_raw).collect()));
        for (id, title, width) in [(1, "", 24.0), (2, "Task", 190.0), (3, "Priority", 110.0), (4, "Due", 156.0)] {
            list.add_column_raw(title, Column::with_id(ColumnId::from_raw(id), width).with_min_width(width).with_max_width(width));
        }
        list.set_column_combo_options(ColumnId::from_raw(3), vec![("Normal".into(), "Normal".into()), ("High".into(), "High".into())]);
        let scroll = list.take_body_scroll_area();
        let body = list.create_body_widget();
        let footer = list.create_footer_widget();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let list = tree.add_child(root, Box::new(list), None, 0);
        let scroll = tree.add_child(list, Box::new(scroll), None, 0);
        let body = tree.add_child(scroll, Box::new(body), None, 0);
        tree.node_mut(scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);
        tree.add_child(list, Box::new(footer), None, 0);
        let icons = builtin_registry();
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let constraints = Constraints::tight(Size::new(WIDTH as f32, HEIGHT as f32));
        macro_rules! frame {
            () => {
                frames.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY)
            };
        }
        let mut current = frame!();
        for attempt in 0..4 {
            if !current.needs_next_frame && !tree.has_pending_composite_choice_work() {
                break;
            }
            assert!(attempt < 3, "ordinary resident mounting must settle");
            if tree.has_pending_composite_choice_work() {
                tree.process_composite_choice_work(&mut router, domains.primary_state_mut(), &mut text, 0);
            }
            current = frame!();
        }
        macro_rules! route {
            ($event:expr) => {
                router.route_input_event(&mut tree, $event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings)
            };
        }
        macro_rules! click {
            ($point:expr) => {{
                let position = $point;
                route!(FusedInputEvent::PointerDown {
                    window_id:   WindowId::PRIMARY,
                    time:        Instant::now(),
                    pos:         position,
                    device:      PointerDevice::Mouse,
                    button:      PointerButton::Primary,
                    click_count: 1,
                });
                route!(FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       position,
                    device:    PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                });
            }};
        }
        let paint = |renderer: &mut WgpuRenderer, frame: &crate::core::app::RetainedSceneTestFrame, stage| {
            assert!(frame.scene_built && !frame.needs_next_frame);
            let mut scene = control_order_scene(frame);
            scene.clear_color = theme.colors.surfaces.base0.into();
            let pixels = render_scene_at_scale(renderer, &compositor, surface, scene, scale);
            std::fs::write(output.join(format!("{scale}x-{stage}.rgba")), &pixels).unwrap();
            pixels
        };
        let consumer = tree.widget_id_for_node(body).unwrap();
        let priority = ColumnId::from_raw(3);
        let row = RowId::from_raw(2);
        let editor = tree.cell_edges[&consumer][&(row.raw(), priority)].editor.owner();
        let editor_node = tree.find_by_id(editor).unwrap();
        assert!(tree.node(editor_node).unwrap().widget.as_any().is::<ComboBox>());
        assert!(
            tree.list_view_cell_edges[&consumer]
                .display_only_dates
                .contains(&(row.raw(), ColumnId::from_raw(4)))
        );
        let cell = tree.get_absolute_paint_rect(editor_node).unwrap();
        let body_rect = tree.get_absolute_paint_rect(body).unwrap();
        assert!(cell.y > body_rect.y);
        let width = (WIDTH as f32 * scale) as u32;
        let rgb = |pixels: &[u8], x: f32, y: f32| {
            let [r, g, b, _] = pixel_at(pixels, width, (x * scale).floor() as u32, (y * scale).floor() as u32);
            [r, g, b]
        };
        let sample_edges = |pixels: &[u8], x| [rgb(pixels, x, cell.y), rgb(pixels, x, cell.bottom() - 1.0 / scale)];
        let top = (cell.y * scale).round() as u32;
        let bottom = (cell.bottom() * scale).round() as u32;
        let stroke_width = scale.round() as u32;
        let unfocused = paint(&mut renderer, &current, "unfocused");
        assert_ne!(sample_edges(&unfocused, cell.x + 10.0), [row_rgb; 2]);
        click!(Point::new(body_rect.x + 50.0, cell.y + 12.0));
        assert_eq!(tree.node(list).unwrap().widget.as_any().downcast_ref::<ListView<Rows>>().unwrap().focused_row(), Some(row));
        assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
        for stage in ["row-focused", "row-focused-hover"] {
            if stage == "row-focused-hover" {
                route!(FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       Point::new(cell.right() - 8.0, cell.y + 12.0),
                    delta:     (0.0, 0.0),
                    device:    PointerDevice::Mouse,
                    buttons:   Default::default(),
                });
            }
            let pixels = paint(&mut renderer, &frame!(), stage);
            assert!(matches!(tree.cell_edges[&consumer][&(row.raw(), priority)].state, State::Idle | State::Hovered));
            for (label, x) in [("Bool", 12.0), ("Task", 50.0), ("Choice", 240.0), ("readonly date", 350.0)] {
                let actual = sample_edges(&pixels, body_rect.x + x);
                if actual != [row_rgb; 2] {
                    interrupted.push((scale, stage, label, actual));
                }
            }
            assert!(
                (top..top + stroke_width)
                    .chain(bottom - stroke_width..bottom)
                    .all(|y| (0..width).all(|x| pixel_at(&pixels, width, x, y)[..3] == row_rgb)),
                "the full row, including crossed separators, has one continuous cursor at {scale}x {stage}"
            );
            let x = cell.x + 10.0;
            assert_eq!(
                rgb(&pixels, x, cell.y - 1.0 / scale),
                rgb(&pixels, x, cell.y - 2.0 / scale),
                "the neutral preceding edge must not form a parallel stroke"
            );
            assert_ne!(rgb(&pixels, x, cell.y + 1.0), row_rgb, "the stroke remains one logical pixel");
        }
        tree.node_mut(editor_node)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ComboBox>()
            .unwrap()
            .apply_availability_policy(false);
        tree.mark_paint_dirty(editor_node);
        let disabled = paint(&mut renderer, &frame!(), "choice-disabled");
        assert_eq!(tree.cell_edges[&consumer][&(row.raw(), priority)].state, State::Disabled);
        assert_ne!(rgb(&disabled, cell.x + 10.0, cell.bottom() - 1.0 / scale), row_rgb);
        assert_eq!(sample_edges(&disabled, body_rect.x + 50.0), [row_rgb; 2]);
        tree.node_mut(editor_node)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ComboBox>()
            .unwrap()
            .apply_availability_policy(true);
        tree.mark_paint_dirty(editor_node);
        frame!();
        click!(Point::new(cell.right() - 8.0, cell.y + 12.0));
        let active = paint(&mut renderer, &frame!(), "choice-captured");
        assert_eq!(tree.cell_edges[&consumer][&(row.raw(), priority)].state, State::Captured);
        assert_eq!(rgb(&active, cell.x + 10.0, cell.bottom() - 1.0 / scale), capture_rgb);
        assert_eq!(rgb(&active, cell.x + 10.0, cell.y - 1.0 / scale), capture_rgb);
        assert_ne!(rgb(&active, cell.x + 10.0, cell.y), row_rgb);
        assert_eq!(sample_edges(&active, body_rect.x + 50.0), [row_rgb; 2]);
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::RELEASE_CAPTURE,
            Some(root),
            domains.primary_state_mut(),
            &mut text,
            None
        ));
        let focused = paint(&mut renderer, &frame!(), "choice-focused");
        assert_eq!(tree.cell_edges[&consumer][&(row.raw(), priority)].state, State::Focused);
        assert_eq!(rgb(&focused, cell.x + 10.0, cell.bottom() - 1.0 / scale), row_rgb, "the authored focus ink is shared with the row cursor");
        assert_ne!(rgb(&focused, cell.x + 10.0, cell.bottom() - 1.0 / scale), capture_rgb, "Focus remains distinct from Capture");
        click!(Point::new(body_rect.x + 50.0, cell.bottom() + 12.0));
        let next = paint(&mut renderer, &frame!(), "focus-next-row");
        assert_eq!(tree.node(list).unwrap().widget.as_any().downcast_ref::<ListView<Rows>>().unwrap().focused_row(), Some(RowId::from_raw(3)));
        assert_ne!(rgb(&next, cell.x + 10.0, cell.y), row_rgb);
        assert_eq!(rgb(&next, body_rect.x + 350.0, cell.bottom()), row_rgb, "live Date shares the next row's cursor");
        click!(Point::new(body_rect.x + 50.0, body_rect.y + 12.0));
        let first = paint(&mut renderer, &frame!(), "first-row-cursor");
        let projection = &tree.list_view_cell_edges[&consumer];
        assert!(projection.row_cursor_at_header.is_some());
        let boundary = projection.boundary.unwrap();
        for x in [12.0, 50.0, 240.0, 350.0] {
            assert_eq!(rgb(&first, body_rect.x + x, boundary - 1.0 / scale), row_rgb);
            assert_ne!(rgb(&first, body_rect.x + x, boundary), row_rgb, "header owns the top stroke once");
        }
        assert_eq!(tree.get_absolute_paint_rect(editor_node), Some(cell));
        assert_eq!(tree.widget_id_for_node(editor_node), Some(editor));
    }
    println!("Row cursor Metal RGBA artifacts: {}", output.display());
    assert!(interrupted.is_empty(), "expected the actual row cursor on both cell edges: {interrupted:?}");
}

#[test]
fn listview_neutral_readonly_date_projection_without_editor_mounts() {
    use crate::model::{date_time::DateTimeSelection, date_value::DateValue};
    struct Dates([RowId; 2]);
    impl DataSource for Dates {
        fn row_ids(&self) -> &[RowId] {
            &self.0
        }
        fn extent(&self) -> Extent {
            Extent::Exact(2)
        }
        fn mode(&self) -> UniverseMode {
            UniverseMode::Snapshot
        }
        fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
            CellCapabilities::default()
        }
        fn read_cell(&self, _: RowId, _: ColumnId) -> ValueState<CellValue> {
            ValueState::Ready(CellValue::DateTime(DateTimeSelection::Date(DateValue {
                year:  2026,
                month: 11,
                day:   29,
            })))
        }
        fn date_time_cell_presentation(&self, _: RowId, _: ColumnId) -> Option<crate::engines::cell_source::DateTimeCellPresentation> {
            Some(crate::engines::cell_source::DateTimeCellPresentation {
                caption:  "Completed".into(),
                severity: crate::engines::cell_source::Severity::Neutral,
                subdued:  true,
            })
        }
        fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
            Vec::new()
        }
    }
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut list = ListView::new(Dates([RowId::from_raw(1), RowId::from_raw(2)]));
    list.add_column_raw("Due", Column::with_id(ColumnId::from_raw(4), 240.0));
    let scroll = list.take_body_scroll_area();
    let body = list.create_body_widget();
    let footer = list.create_footer_widget();
    let list = tree.add_child(root, Box::new(list), None, 0);
    let scroll = tree.add_child(list, Box::new(scroll), None, 0);
    let body = tree.add_child(scroll, Box::new(body), None, 0);
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(body);
    tree.add_child(list, Box::new(footer), None, 0);
    let mut frames = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new_with_system_ui();
    frames.frame_with_appearance(
        &mut tree,
        root,
        Constraints::tight(Size::new(240.0, 100.0)),
        &Theme::light(),
        &mut text,
        &builtin_registry(),
        &InteractionDomains::new(),
        WindowId::PRIMARY,
    );
    let owner = tree.widget_id_for_node(body).unwrap();
    assert!(tree.children(body).is_empty());
    assert!(tree.cell_edges.get(&owner).is_none_or(|edges| edges.is_empty()));
    assert_eq!(tree.list_view_cell_edges[&owner].display_only_dates.len(), 2);
}

#[test]
fn listview_square_cell_seams_actual_metal_geometry_1x_2x_fractional() {
    use std::io::Write;
    let artifact = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/evidence/hal391/cell-seams")
        .join(format!("{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&artifact).unwrap();
    for scale in [1.0, 2.0, 1.5] {
        for pinned in [false, true] {
            for leading_visible in [true, false] {
                let (mut renderer, compositor, surface) = setup_with_size_and_scale(320, 176, scale).expect("real Metal required");
                assert_eq!(renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
                let mut theme = Theme::light_with_density(DensityMode::Regular);
                theme.colors.accents.primary = crate::core::paint::Color::from_hex(0x2563B8);
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(Flex::row().with_align_items(Alignment::Start)), None, 0);
                let projects = tree.add_child(root, Box::new(Label::new("Project")), None, 0);
                let mut list = ListView::new(Rows((1..=9).map(RowId::from_raw).collect())).with_leading_cell_edge_at_rest(leading_visible);
                let domain = if pinned { ColumnScrollDomain::PinnedLeft } else { ColumnScrollDomain::Scrollable };
                list.add_column_raw(
                    "",
                    Column::with_id(ColumnId::from_raw(1), 24.0)
                        .with_min_width(24.0)
                        .with_max_width(24.0)
                        .with_sortable(false)
                        .with_scroll_domain(domain),
                );
                list.add_column_raw("Task", Column::with_id(ColumnId::from_raw(2), 180.0));
                list.add_column_raw("Priority", Column::with_id(ColumnId::from_raw(3), 96.0));
                list.set_column_combo_options(ColumnId::from_raw(3), vec![("Normal".into(), "Normal".into())]);
                let link = HorizontalScrollLink::new();
                let freeze = Rc::new(Cell::new(false));
                list.set_horizontal_scroll_link(link.clone(), freeze.clone());
                let scroll = list
                    .take_body_scroll_area()
                    .enable_horizontal_scrollbar(true)
                    .with_horizontal_scroll_link(link)
                    .with_horizontal_freeze(freeze);
                let body = list.create_body_widget();
                let footer = list.create_footer_widget();
                let list = tree.add_child(root, Box::new(list), None, 0);
                let scroll = tree.add_child(list, Box::new(scroll), None, 0);
                let body = tree.add_child(scroll, Box::new(body), None, 0);
                tree.node_mut(scroll)
                    .unwrap()
                    .widget
                    .as_any_mut()
                    .downcast_mut::<ScrollArea>()
                    .unwrap()
                    .wire_content(body);
                tree.add_child(list, Box::new(footer), None, 0);
                tree.replace_widget_only(
                    root,
                    Box::new(
                        SplitPane::horizontal(projects, list)
                            .initial_ratio(0.253)
                            .leading_min(60.0)
                            .trailing_min(180.0)
                            .with_interaction_policy(SplitPaneInteractionPolicy {
                                divider_visibility: SplitPaneDividerVisibility::Always,
                            }),
                    ),
                );
                let mut text = FontManagerTextEngine::new_with_system_ui();
                let icons = builtin_registry();
                let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
                let mut domains = InteractionDomains::new();
                let mut router = EventRouter::new();
                let mut geometry = String::new();
                let mut peer_fragment = None;
                for (stage, offset, y_offset) in [
                    ("initial", 0.0, 0.0),
                    ("row-aligned", 31.0, 24.0),
                    ("partial-row", 31.0, 17.0),
                    ("fractional-row", 31.25, 17.25),
                    ("captured", 1000.0, 0.0),
                    ("focused", 1000.0, 0.0),
                    ("header-hidden", 0.0, 0.0),
                    ("header-restored", 0.0, 0.0),
                ] {
                    if stage != "initial" && stage != "focused" {
                        tree.node_mut(scroll)
                            .unwrap()
                            .widget
                            .as_any_mut()
                            .downcast_mut::<ScrollArea>()
                            .unwrap()
                            .scroll_to(offset, y_offset);
                        tree.mark_layout_dirty(body);
                    }
                    if stage == "header-hidden" || stage == "header-restored" {
                        tree.node_mut(list)
                            .unwrap()
                            .widget
                            .as_any_mut()
                            .downcast_mut::<ListView<Rows>>()
                            .unwrap()
                            .set_header_visible(stage == "header-restored");
                        tree.mark_layout_dirty(list);
                    }
                    if stage == "captured" {
                        let editor = tree
                            .children(body)
                            .into_iter()
                            .find(|id| {
                                tree.node(*id).unwrap().widget.as_any().is::<ComboBox>()
                                    && tree.get_absolute_paint_rect(*id).unwrap().y == tree.get_absolute_paint_rect(body).unwrap().y
                            })
                            .unwrap();
                        let rect = tree.get_absolute_paint_rect(editor).unwrap();
                        let scroll = tree.cumulative_scroll_offset(editor);
                        let pos = Point::new(rect.right() - scroll.0 - 8.0, rect.y - scroll.1 + rect.height * 0.5);
                        for event in [
                            FusedInputEvent::PointerDown {
                                window_id: WindowId::PRIMARY,
                                time: Instant::now(),
                                pos,
                                device: PointerDevice::Mouse,
                                button: PointerButton::Primary,
                                click_count: 1,
                            },
                            FusedInputEvent::PointerUp {
                                window_id: WindowId::PRIMARY,
                                time: Instant::now(),
                                pos,
                                device: PointerDevice::Mouse,
                                button: PointerButton::Primary,
                            },
                        ] {
                            router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut BindingRegistry::new());
                        }
                    } else if stage == "focused" {
                        // The same semantic operation selected by App's structural
                        // Escape intake. A raw captured key deliberately is not
                        // that App operation and can remain inside the editor.
                        assert!(router.handle_engine_action(
                            &mut tree,
                            crate::runtime::actions::ActionId::RELEASE_CAPTURE,
                            Some(root),
                            domains.primary_state_mut(),
                            &mut text,
                            None
                        ));
                        assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
                    }
                    let mut frame = None;
                    for attempt in 0..4 {
                        if tree.has_pending_composite_choice_work() {
                            tree.process_composite_choice_work(&mut router, domains.primary_state_mut(), &mut text, 0);
                        }
                        let current = frames.frame_with_appearance(
                            &mut tree,
                            root,
                            Constraints::tight(Size::new(320.0, 176.0)),
                            &theme,
                            &mut text,
                            &icons,
                            &domains,
                            WindowId::PRIMARY,
                        );
                        let pending = current.needs_next_frame || tree.has_pending_composite_choice_work();
                        frame = Some(current);
                        if !pending {
                            break;
                        }
                        assert!(attempt < 3, "resident work and geometry must settle for {stage}");
                    }
                    let frame = frame.unwrap();
                    let peer = frames.local_fragment(tree.node(projects).unwrap().id).unwrap();
                    if stage == "focused" {
                        assert!(Arc::ptr_eq(peer_fragment.as_ref().unwrap(), &peer), "a cue-only change with clean geometry retains the unrelated peer");
                    }
                    peer_fragment = Some(peer);
                    let projection = &tree.list_view_cell_edges[&tree.node(body).unwrap().id];
                    if matches!(stage, "partial-row" | "fractional-row" | "header-hidden") {
                        assert!(projection.spans.is_empty(), "no invented viewport-top edge for {stage}");
                    } else {
                        assert!(!projection.spans.is_empty(), "actual coincident cell edges transfer for {stage}");
                    }
                    if matches!(stage, "captured" | "focused") {
                        let expected = if stage == "captured" {
                            crate::core::theme::ControlChromeState::Captured
                        } else {
                            crate::core::theme::ControlChromeState::Focused
                        };
                        assert!(
                            projection
                                .spans
                                .iter()
                                .any(|s| s.edge == crate::core::appearance::ListViewHeaderEdge::Cell(expected)),
                            "real routed {stage} cue transfers: {:?}, focused={:?}, mode={:?}",
                            projection.spans,
                            domains.primary_state().focus_manager.focused(),
                            domains.primary_state().keyboard_mode
                        );
                    }
                    let header_rects = rectangles(&frames.overlay_fragment(tree.node(list).unwrap().id).unwrap());
                    let body_rects = rectangles(&frames.local_fragment(tree.node(body).unwrap().id).unwrap());
                    if leading_visible {
                        assert!(projection.leading_idle_spans.is_empty());
                    } else if stage == "initial" {
                        assert!(
                            !projection.leading_idle_spans.is_empty(),
                            "actual open leading boundary is qualified: scale={scale} pinned={pinned} geometry={:?} cells={:?}",
                            tree.own_presentation_geometry(body, scale).map(|g| (g.rect, g.clip, g.cumulative_scroll)),
                            &projection.allocations[..projection.allocations.len().min(3)]
                        );
                    }
                    for span in &projection.leading_idle_spans {
                        let x = span.position + projection.body_scroll.0;
                        let y = (span.start + span.end) * 0.5 + projection.body_scroll.1;
                        assert!(
                            !body_rects.iter().any(|r| r.z_index == crate::core::paint::LAYER_FOCUS + 1
                                && (r.rect.x - x).abs() < 0.0001
                                && r.rect.width <= 3.0
                                && r.rect.y < y
                                && r.rect.bottom() > y),
                            "idle leading edge is omitted only over its prepared span"
                        );
                    }
                    for span in &projection.spans {
                        let midpoint = (span.start + span.end) * 0.5;
                        let boundary = projection.boundary.unwrap();
                        let candidates: Vec<_> = header_rects
                            .iter()
                            .filter(|r| r.rect.x < midpoint && r.rect.right() > midpoint && r.rect.height <= 3.0 && (r.rect.bottom() - boundary).abs() < 0.0001)
                            .collect();
                        assert_eq!(candidates.len(), 1, "one header-side stroke at {stage} {span:?}");
                        let body_x = midpoint + projection.body_scroll.0;
                        let body_y = boundary + projection.body_scroll.1;
                        assert!(
                            !body_rects
                                .iter()
                                .any(|r| r.rect.x < body_x && r.rect.right() > body_x && r.rect.height <= 3.0 && (r.rect.y - body_y).abs() < 0.0001),
                            "no duplicate body-side stroke at {stage}"
                        );
                    }
                    let editors: Vec<_> = tree
                        .children(body)
                        .into_iter()
                        .filter(|id| tree.node(*id).unwrap().widget.as_any().is::<Checkbox>())
                        .collect();
                    assert!(!editors.is_empty());
                    for id in editors {
                        let rect = tree.get_absolute_paint_rect(id).unwrap();
                        assert_eq!(rect.width, 24.0);
                        assert_eq!(rect.height, 24.0);
                        geometry.push_str(&format!(
                            "{stage} checkbox {:?} {:?} scroll {:?}\n",
                            tree.node(id).unwrap().id,
                            rect,
                            tree.cumulative_scroll_offset(id)
                        ));
                    }
                    for (label, id) in [("splitter", root), ("header", list), ("body", body)] {
                        let owner = tree.node(id).unwrap().id;
                        for rect in rectangles(&frames.local_fragment(owner).unwrap()) {
                            geometry.push_str(&format!("{stage} {label} z={} {:?}\n", rect.z_index, rect.rect));
                        }
                    }
                    let mut builder = SceneBuilder::with_scale_factor(scale);
                    builder.set_clear_color(theme.colors.surfaces.base0.into());
                    builder.push_retained_fragment(frame.scene_root.into());
                    let plan = DrawPlanBuilder::new()
                        .build_multi(&HashMap::from([(surface, builder.build())]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                        .unwrap();
                    let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("seam Compile");
                    let pixels = read_compiled_surface(&mut renderer, &compiled, surface).expect("actual seam GPU readback");
                    if matches!(stage, "initial" | "row-aligned" | "header-restored") {
                        let span = projection.spans.first().unwrap();
                        let x = (((span.start + span.end) * 0.5) * scale).floor() as usize;
                        let y = (projection.boundary.unwrap() * scale).round() as usize;
                        let pixel = |y: usize| &pixels[(y * (320.0 * scale) as usize + x) * 4..][..3];
                        assert_ne!(pixel(y - 1), pixel(y), "strong header stroke then cell fill");
                        assert_eq!(pixel(y), pixel(y + 1), "no second parallel strip in real GPU pixels");
                    }
                    let name = format!("{scale}x-{}-{leading_visible}-{stage}", if pinned { "pinned" } else { "scrollable" });
                    let mut file = std::fs::File::create(artifact.join(format!("{name}.ppm"))).unwrap();
                    write!(file, "P6\n{} {}\n255\n", (320.0 * scale) as u32, (176.0 * scale) as u32).unwrap();
                    for pixel in pixels.chunks_exact(4) {
                        file.write_all(&pixel[..3]).unwrap();
                    }
                }
                std::fs::write(artifact.join(format!("{scale}x-{pinned}-{leading_visible}-geometry.txt")), geometry).unwrap();
                let body_owner = tree.node(body).unwrap().id;
                let declaration = tree.list_view_cell_edges[&body_owner].declaration.clone();
                let mounts: Vec<_> = tree
                    .children(body)
                    .into_iter()
                    .map(|id| tree.concrete_mount(tree.node(id).unwrap().id).unwrap())
                    .collect();
                for width in [300.0, 320.0] {
                    frames.frame_with_appearance(
                        &mut tree,
                        root,
                        Constraints::tight(Size::new(width, 176.0)),
                        &theme,
                        &mut text,
                        &icons,
                        &domains,
                        WindowId::PRIMARY,
                    );
                    let projection = &tree.list_view_cell_edges[&body_owner];
                    assert_eq!(projection.declaration, declaration);
                    assert!(projection.spans.iter().all(|s| s.start >= 0.0 && s.end <= width));
                    assert!(mounts.iter().all(|m| m.is_live() && tree.concrete_mount(m.owner()).as_ref() == Some(m)), "resize retains concrete editors");
                }
                // Capture needs a live root. Retirement must invalidate even
                // a previously published relationship.
                let snapshot = crate::core::appearance::FrameworkAppearanceSnapshot::capture(&domains, WindowId::PRIMARY, &tree).unwrap();
                tree.remove_node(root);
                assert!(!declaration.header.is_live() && !declaration.scroll.is_live() && !declaration.body.is_live());
                tree.prepare_cell_edges(root, Some(&snapshot));
                assert!(tree.list_view_cell_edges.is_empty(), "retired relation cannot lend a boundary to a new mount");
            }
        }
    }
    println!("Actual cell seam artifacts: {}", artifact.display());
}

#[test]
fn listview_full_cell_checked_hover_real_metal_contrast_and_capture() {
    checked_cell_cases(&[(false, true, 2.0), (true, true, 2.0)]);
}

#[test]
fn listview_stock_graphite_checked_contrast_real_metal() {
    checked_cell_cases(&[1.0, 1.25, 1.5, 2.0].map(|scale| (true, false, scale)));
}

fn checked_cell_cases(cases: &[(bool, bool, f32)]) {
    use crate::{
        core::{
            appearance::contrast_ratio,
            rect_authority::UpdateAuthorityGuard,
            widget::{UpdateContext, Widget},
        },
        widgets::tabular_view::data_adapter::{ColumnInvalidationScope, ListViewRowPresentation},
    };
    use std::{cell::RefCell, io::Write};

    struct BoolRows {
        ids:     [RowId; 2],
        values:  Rc<RefCell<[bool; 2]>>,
        commits: Rc<Cell<usize>>,
        events:  Vec<DataInvalidationEvent>,
    }
    impl DataSource for BoolRows {
        fn row_ids(&self) -> &[RowId] {
            &self.ids
        }
        fn extent(&self) -> Extent {
            Extent::Exact(2)
        }
        fn mode(&self) -> UniverseMode {
            UniverseMode::Snapshot
        }
        fn read_cell(&self, row: RowId, col: ColumnId) -> ValueState<CellValue> {
            ValueState::Ready(if col.raw() == 1 {
                CellValue::Bool(self.values.borrow()[row.raw() as usize - 1])
            } else {
                CellValue::String(if row.raw() == 2 { "Clean workspace" } else { "Open task" }.into())
            })
        }
        fn capabilities(&self, _: RowId, col: ColumnId) -> CellCapabilities {
            CellCapabilities {
                editable: col.raw() == 1,
                committable: col.raw() == 1,
                ..Default::default()
            }
        }
        fn row_presentation(&self, row: RowId) -> Option<ListViewRowPresentation> {
            self.values.borrow()[row.raw() as usize - 1].then_some(ListViewRowPresentation::Subdued { strength: 0.08 })
        }
        fn commit_cell(&mut self, row: RowId, col: ColumnId, value: CellValue) -> bool {
            let CellValue::Bool(value) = value else {
                return false;
            };
            if col.raw() != 1 || !(1..=2).contains(&row.raw()) {
                return false;
            }
            self.values.borrow_mut()[row.raw() as usize - 1] = value;
            self.commits.set(self.commits.get() + 1);
            self.events.push(DataInvalidationEvent::CellsInvalidated {
                rows:    vec![row],
                columns: ColumnInvalidationScope::All,
            });
            true
        }
        fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
            std::mem::take(&mut self.events)
        }
    }
    let artifact = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/evidence/hal391/checked-hover")
        .join(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
                .to_string(),
        );
    std::fs::create_dir_all(&artifact).unwrap();
    for &(dark, custom, scale) in cases {
        let width = (320.0 * scale) as usize;
        let height = (104.0 * scale) as usize;
        let case = if custom { dark.to_string() } else { format!("graphite-{scale}x") };
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(320, 104, scale).expect("actual Metal required");
        assert_eq!(renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
        let mut theme = if dark {
            Theme::dark_with_density(DensityMode::Regular)
        } else {
            Theme::light_with_density(DensityMode::Regular)
        };
        if custom {
            let colors = if dark {
                [0x527BA6, 0x618CB7, 0x7B9CBC, 0x2B3F53, 0x87ACD0]
            } else {
                [0x4A6F98, 0x3B6089, 0x7295B8, 0xDFE8F3, 0x4A6F98]
            }
            .map(crate::core::paint::Color::from_hex);
            theme.colors.accents.primary = colors[0];
            theme.colors.accents.hover = colors[1];
            theme.colors.accents.muted = colors[2];
            theme.colors.accents.background = colors[3];
            theme.colors.borders.focus = colors[4];
        }
        let values = Rc::new(RefCell::new([false, true]));
        let commits = Rc::new(Cell::new(0));
        let mut list = ListView::new(BoolRows {
            ids:     [RowId::from_raw(1), RowId::from_raw(2)],
            values:  values.clone(),
            commits: commits.clone(),
            events:  Vec::new(),
        })
        .with_leading_cell_edge_at_rest(false);
        list.add_column_raw(
            "",
            Column::with_id(ColumnId::from_raw(1), 24.0)
                .with_min_width(24.0)
                .with_max_width(24.0)
                .with_sortable(false),
        );
        list.add_column_raw("Task", Column::with_id(ColumnId::from_raw(2), 180.0));
        let scroll_widget = list.take_body_scroll_area();
        let body_widget = list.create_body_widget();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::row()), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Peer")), None, 0);
        tree.set_flex(peer, FlexParams::fixed(60.0));
        let list = tree.add_child(root, Box::new(list), None, 0);
        tree.set_flex(list, FlexParams::flexible(1.0));
        let scroll = tree.add_child(list, Box::new(scroll_widget), None, 0);
        let body = tree.add_child(scroll, Box::new(body_widget), None, 0);
        tree.node_mut(scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let icons = builtin_registry();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let mut published_scene: Option<Arc<[SceneNode]>> = None;
        let mut facts = String::new();
        macro_rules! render {
            ($name:expr, $time:expr) => {{
                frames.advance_transition_time($time);
                for node in tree.children(body) {
                    if !tree.node(node).unwrap().widget.as_any().is::<Checkbox>() {
                        continue;
                    }
                    let _guard = UpdateAuthorityGuard::enter();
                    let mut cx = UpdateContext::new(Some(frames.animation_context()));
                    cx.begin_widget_update_for_owner(tree.node(node).unwrap().id);
                    tree.node_mut(node).unwrap().widget.update(0.0, &mut cx);
                    let (paint, subtree, layout) = cx.take_widget_invalidations();
                    assert!(!subtree && !layout);
                    if paint {
                        tree.mark_paint_dirty(node);
                    }
                }
                let frame = frames.frame_with_appearance(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(320.0, 104.0)),
                    &theme,
                    &mut text,
                    &icons,
                    &domains,
                    WindowId::PRIMARY,
                );
                let mut builder = SceneBuilder::with_scale_factor(scale);
                builder.set_clear_color(theme.colors.surfaces.base0.into());
                // A quiet retained frame publishes nothing. App keeps the previous
                // scene visible, so read back that scene instead of clearing it.
                if frame.scene_built {
                    assert!(!frame.scene_root.is_empty(), "the mounted list must be present");
                    published_scene = Some(frame.scene_root.into());
                } else {
                    assert!(!frame.visual_changed && frame.scene_root.is_empty());
                }
                facts.push_str(&format!("{} scene_built={}\n", $name, frame.scene_built));
                builder.push_retained_fragment(Arc::clone(published_scene.as_ref().unwrap()));
                let plan = DrawPlanBuilder::new()
                    .build_multi(&HashMap::from([(surface, builder.build())]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
                    .unwrap();
                let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("full-cell hover Compile");
                let pixels = read_compiled_surface(&mut renderer, &compiled, surface).expect("actual hover Metal readback");
                let mut file = std::fs::File::create(artifact.join(format!("{case}-{}.ppm", $name))).unwrap();
                write!(file, "P6\n{width} {height}\n255\n").unwrap();
                for pixel in pixels.chunks_exact(4) {
                    file.write_all(&pixel[..3]).unwrap();
                }
                for node in tree.children(body) {
                    if let Some(cb) = tree.node(node).unwrap().widget.as_any().downcast_ref::<Checkbox>() {
                        facts.push_str(&format!(
                            "{} {:?}: checked={} check_t={} hover_t={} press_t={} disabled={}\n",
                            $name,
                            tree.node(node).unwrap().id,
                            cb.is_checked(),
                            cb.check_visual_progress_for_test(),
                            cb.hover_visual_progress_for_test(),
                            cb.press_visual_progress_for_test(),
                            cb.is_disabled()
                        ));
                    }
                }
                pixels
            }};
        }
        let resting = render!("resting", 0.0);
        let editors: Vec<_> = tree
            .children(body)
            .into_iter()
            .filter(|n| tree.node(*n).unwrap().widget.as_any().is::<Checkbox>())
            .collect();
        assert_eq!(editors.len(), 2);
        let checked = *editors
            .iter()
            .find(|n| tree.node(**n).unwrap().widget.as_any().downcast_ref::<Checkbox>().unwrap().is_checked())
            .unwrap();
        let unchecked = *editors
            .iter()
            .find(|n| !tree.node(**n).unwrap().widget.as_any().downcast_ref::<Checkbox>().unwrap().is_checked())
            .unwrap();
        let rect = tree.get_absolute_paint_rect(checked).unwrap();
        assert_eq!((rect.width, rect.height), (24.0, 24.0));
        facts.push_str(&format!("checked_rect={rect:?}\n"));
        let assert_mark = |pixels: &[u8], rect: RectF, stage: &str| {
            let pixel = |x: f32, y: f32| {
                let i = ((y * scale) as usize * width + (x * scale) as usize) * 4;
                crate::core::paint::Color::from_srgb(pixels[i] as f32 / 255.0, pixels[i + 1] as f32 / 255.0, pixels[i + 2] as f32 / 255.0, 1.0)
            };
            let size = theme.geometry.checkbox.size;
            let snap = |value| crate::core::math::snap_to_physical(value, scale);
            let left = snap(rect.x + (rect.width - size) * 0.5);
            let top = snap(rect.y + (rect.height - size) * 0.5);
            let right = snap(rect.x + (rect.width + size) * 0.5);
            let bottom = snap(rect.y + (rect.height + size) * 0.5);
            let inset = 2.0 * theme.geometry.checkbox.border_thickness;
            let interior = RectF::new(left + inset, top + inset, (right - left - 2.0 * inset).max(0.0), (bottom - top - 2.0 * inset).max(0.0));
            let fill = pixel(interior.x + 1.0 / scale, interior.y + 1.0 / scale);
            let mut contrast = 1.0_f32;
            for y in 0..(interior.height * scale).floor() as usize {
                for x in 0..(interior.width * scale).floor() as usize {
                    contrast = contrast.max(contrast_ratio(pixel(interior.x + (x as f32 + 0.5) / scale, interior.y + (y as f32 + 0.5) / scale), fill));
                }
            }
            assert!(contrast >= 4.5, "actual composed checked glyph contrast: {stage} dark={dark} {contrast}");
            contrast
        };
        let resting_contrast = assert_mark(&resting, rect, "resting");
        facts.push_str(&format!("resting contrast={resting_contrast}\n"));
        let owner = tree.concrete_mount(tree.node(checked).unwrap().id).unwrap();
        let peer_fragment = frames.local_fragment(tree.node(peer).unwrap().id).unwrap();
        macro_rules! route {
            ($event:expr) => {
                router.route_input_event(&mut tree, $event, Some(root), &mut text, Some(frames.animation_context()), domains.primary_state_mut(), &mut bindings)
            };
        }
        macro_rules! motion {
            ($pos:expr) => {
                route!(FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       $pos,
                    delta:     (0.0, 0.0),
                    device:    PointerDevice::Mouse,
                    buttons:   PointerButtonsState::default(),
                })
            };
        }
        macro_rules! press {
            ($pos:expr, $down:expr) => {
                route!(if $down {
                    FusedInputEvent::PointerDown {
                        window_id:   WindowId::PRIMARY,
                        time:        Instant::now(),
                        pos:         $pos,
                        device:      PointerDevice::Mouse,
                        button:      PointerButton::Primary,
                        click_count: 1,
                    }
                } else {
                    FusedInputEvent::PointerUp {
                        window_id: WindowId::PRIMARY,
                        time:      Instant::now(),
                        pos:       $pos,
                        device:    PointerDevice::Mouse,
                        button:    PointerButton::Primary,
                    }
                })
            };
        }
        let mark = Point::new(rect.x + 12.0, rect.y + 12.0);
        let title = Point::new(rect.right() + 30.0, rect.y + 12.0);
        for (stage, pos, time) in [
            ("row-hover", title, 0.2),
            ("editor-hover", mark, 0.4),
            ("leave", title, 0.6),
            ("reentry", mark, 0.8),
        ] {
            motion!(pos);
            let entered = render!(format!("{stage}-start"), time);
            if stage == "row-hover" {
                assert_ne!(entered, resting, "actual row hover must change the presented pixels");
            }
            let pixels = render!(stage, time + 0.12);
            let cb = tree.node(checked).unwrap().widget.as_any().downcast_ref::<Checkbox>().unwrap();
            assert!(cb.is_checked());
            assert_eq!(cb.check_visual_progress_for_test(), 1.0);
            let editor_hover = stage == "editor-hover" || stage == "reentry";
            assert_eq!(cb.hover_visual_progress_for_test(), if editor_hover { 1.0 } else { 0.0 });
            assert_eq!(tree.get_absolute_paint_rect(checked), Some(rect));
            let contrast = assert_mark(&pixels, rect, stage);
            facts.push_str(&format!("{stage} contrast={contrast}\n"));
            assert_eq!(tree.concrete_mount(owner.owner()).as_ref(), Some(&owner));
            assert!(Arc::ptr_eq(&peer_fragment, &frames.local_fragment(tree.node(peer).unwrap().id).unwrap()));
        }
        press!(title, true);
        press!(title, false);
        let selected = render!("selected", 1.1);
        let selected_contrast = assert_mark(&selected, rect, "selected");
        facts.push_str(&format!("selected contrast={selected_contrast}\n"));
        // SPEC-HAL-111 §4, INV-A3. Primary Down activates immediately.
        // An outside release retires pointer state without undoing that write.
        press!(mark, true);
        assert_eq!((*values.borrow(), commits.get()), ([false, false], 1));
        assert_eq!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(owner.owner()));
        render!("toggled-off-down", 1.2);
        let outside = Point::new(rect.right() + 60.0, rect.bottom() + 10.0);
        motion!(outside);
        assert_eq!((*values.borrow(), commits.get()), ([false, false], 1));
        press!(outside, false);
        assert_eq!((*values.borrow(), commits.get()), ([false, false], 1));
        assert!(domains.primary_state().pointer_capture_manager.active_pointers().is_empty());
        render!("toggled-off-outside-release", 1.4);
        assert_eq!(tree.concrete_mount(owner.owner()).as_ref(), Some(&owner));
        assert_eq!(tree.get_absolute_paint_rect(checked), Some(rect));
        assert!(Arc::ptr_eq(&peer_fragment, &frames.local_fragment(tree.node(peer).unwrap().id).unwrap()));
        let open_rect = tree.get_absolute_paint_rect(unchecked).unwrap();
        facts.push_str(&format!("initial_unchecked_rect={open_rect:?}\n"));
        let corner = Point::new(open_rect.x + 3.0, open_rect.y + 3.0);
        press!(corner, true);
        assert_eq!((*values.borrow(), commits.get()), ([true, false], 2));
        let pressed = render!("toggled-on-down", 1.5);
        assert_mark(&pressed, open_rect, "toggled-on-down");
        let pressed = render!("toggled-on-held", 1.6);
        assert_mark(&pressed, open_rect, "toggled-on-held");
        press!(corner, false);
        assert_eq!((*values.borrow(), commits.get()), ([true, false], 2));
        assert!(domains.primary_state().pointer_capture_manager.active_pointers().is_empty());
        let committed = render!("toggled-on-release", 1.8);
        assert_mark(&committed, open_rect, "toggled-on-release");
        tree.node_mut(checked)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<Checkbox>()
            .unwrap()
            .set_disabled(true);
        tree.mark_paint_dirty(checked);
        render!("disabled", 2.0);
        press!(mark, true);
        press!(mark, false);
        render!("disabled-input", 2.2);
        assert_eq!((*values.borrow(), commits.get()), ([true, false], 2));
        assert!(domains.primary_state().pointer_capture_manager.active_pointers().is_empty());
        std::fs::write(artifact.join(format!("{case}-facts.txt")), facts).unwrap();
    }
    println!("Actual checked hover artifacts: {}", artifact.display());
}
