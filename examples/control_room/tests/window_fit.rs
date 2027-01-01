use super::*;
use halcyon::{
    core::{
        app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree},
        math::Point,
        rect_authority::LayoutAuthorityGuard,
        theme::Theme,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::text_field::TextField,
};

fn inside(tree: &WidgetTree, node: halcyon::core::widget_tree::NodeId, root: halcyon::core::widget_tree::NodeId) -> bool {
    let mut current = Some(node);
    while let Some(node) = current {
        if node == root {
            return true;
        }
        current = tree.parent(node);
    }
    false
}

fn assert_menu_offer_contained(tree: &WidgetTree, node: halcyon::core::widget_tree::NodeId, face: RectF) {
    let scroll = tree.cumulative_scroll_offset(node);
    let face = face.translate(-scroll.0, -scroll.1);
    let last_row = RectF::new(face.x, face.bottom() - 3.0 - 24.0, face.width, 24.0);
    let mut current = tree.parent(node);
    let mut effective: Option<RectF> = None;
    let mut inner_scroll = None;
    let mut menu_pane = None;
    while let Some(ancestor) = current {
        let widget = tree.node(ancestor).unwrap().widget();
        let allocation = tree.get_absolute_paint_rect(ancestor).unwrap();
        let offset = tree.cumulative_scroll_offset(ancestor);
        if let Some(local_clip) = widget.clip_bounds() {
            let clip = local_clip.translate(allocation.x - offset.0, allocation.y - offset.1);
            assert_eq!(face.intersection(&clip), Some(face), "the whole retained offer survives {}: {face:?} / {clip:?}", widget.debug_type_name());
            assert!(last_row.y >= clip.y && last_row.bottom() + 3.0 <= clip.bottom(), "the last row and bottom padding survive: {last_row:?} / {clip:?}");
            effective = Some(effective.map_or(clip, |previous| previous.intersection(&clip).unwrap()));
            if inner_scroll.is_none()
                && let Some(scroll_area) = widget.as_any().downcast_ref::<halcyon::widgets::scroll_area::ScrollArea>()
            {
                assert_eq!(scroll_area.supported_scroll_axis(), halcyon::core::scroll_link::ScrollAxis::Both);
                inner_scroll = Some(clip);
            } else if inner_scroll.is_some() && menu_pane.is_none() && widget.debug_type_name() == "Underlay" {
                menu_pane = Some(clip);
            }
        }
        current = tree.parent(ancestor);
    }
    assert_eq!(inner_scroll.expect("the actual inner menu scrollport").height, 237.0);
    assert_eq!(menu_pane.expect("the actual fixed-height menu pane").height, 267.0);
    assert_eq!(face.intersection(&effective.unwrap()), Some(face));
}

#[test]
fn control_room_window_fit_uses_the_real_viewport_and_retains_each_live_sheet() {
    let mut text = FontManagerTextEngine::new();
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    for page in Page::ALL {
        let shared = Model::shared(page);
        let actions: Actions = Rc::new(|_| {});
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(heading::workspace_column()), None, 0);
        let header = heading::mount_workspace(&mut tree, root, page, &actions);
        let board = mount(
            &mut tree,
            root,
            scroll_area(
                halcyon::core::composition::viewport_content(
                    Size::new(1200.0, 768.0),
                    widget(Flex::row().with_align_items(halcyon::core::layout::Alignment::Stretch)).capture(),
                )
                .unwrap(),
            )
            .with_horizontal_scrollbar(true)
            .with_flex(halcyon::core::layout::FlexParams::new(1.0, 1.0, 0.0)),
        )
        .unwrap();
        let mut ui = sheets::mount_board(&mut tree, board.clone(), &shared, &actions);
        compose::column(&mut tree, root, halcyon::core::layout::FlexParams::fixed(24.0), 0.0);
        let snapshot = shared.lock().unwrap().clone();
        ui.project(&mut tree, &snapshot);
        let field = tree
            .iter_nodes()
            .find_map(|(id, node)| node.widget().as_any().is::<TextField>().then_some(id))
            .unwrap();
        let handle = tree.widget_handle::<TextField>(field).unwrap();
        tree.set_text_field_text(&handle, "resize-draft").unwrap();
        let identity = tree.widget_id_for_node(field);
        let board_node = tree.resolve_widget(&board).unwrap();

        for theme in [Theme::dark(), Theme::light()] {
            // An independent ordinary Button measurement supplies its actual
            // caption/padding minimum; it is not another mounted-sheet layout.
            let mut measurement = WidgetTree::new();
            let measured_root = measurement.create_root(Box::new(Flex::row()), None, 0);
            let button = mount(&mut measurement, measured_root, widget(Button::with_text("Acknowledge")).capture()).unwrap();
            let caption = mount(
                &mut measurement,
                measured_root,
                widget(Label::new("Controller mode").with_size(12.0).with_color_role(LabelColorRole::Secondary)).capture(),
            )
            .unwrap();
            let asset_caption = mount(
                &mut measurement,
                measured_root,
                widget(
                    Label::new("Export compressor · Train A")
                        .with_size(12.0)
                        .with_color_role(LabelColorRole::Secondary),
                )
                .capture(),
            )
            .unwrap();
            ticker.begin_frame();
            {
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(&mut measurement, measured_root, Constraints::new(0.0, f32::INFINITY, 0.0, 26.0), &theme, &mut text, None);
            }
            let natural_width = measurement.get_rect(measurement.resolve_widget(&button).unwrap()).unwrap().width;
            let caption_width = measurement.get_rect(measurement.resolve_widget(&caption).unwrap()).unwrap().width;
            let asset_caption_width = measurement.get_rect(measurement.resolve_widget(&asset_caption).unwrap()).unwrap().width;
            for (width, height) in [(1920.0, 1080.0), (1440.0, 960.0), (3008.0, 1630.0), (1024.0, 700.0), (1920.0, 1080.0)] {
                ticker.begin_frame();
                ui.project_theme(&mut tree, &theme, &snapshot);
                tree.mark_subtree_dirty(root);
                {
                    let _layout = LayoutAuthorityGuard::enter();
                    layout_tree(&mut tree, root, Constraints::tight(Size::new(width, height)), &theme, &mut text, None);
                    compute_absolute_positions(&mut tree, root, Point::zero());
                    compute_absolute_paint_rects(&mut tree, root, Point::zero());
                    tree.compute_viewports(root);
                }

                let viewport = tree.children(root)[1];
                assert_eq!(tree.get_rect(viewport).unwrap(), RectF::new(0.0, 40.0, width, height - 64.0));
                let content = tree.get_content_size(board_node).unwrap();
                assert_eq!(content.width, width.max(1200.0), "{} fits its width", page.title());
                if width >= 1440.0 {
                    assert_eq!(content.height, height - 64.0, "{} fits its laptop/desktop body", page.title());
                } else {
                    assert!(content.height >= height - 64.0 && content.height <= 1016.0, "{} remains reachable at small sizes: {content:?}", page.title());
                }
                assert_eq!(tree.widget_id_for_node(field), identity);
                assert_eq!(tree.read_widget(&handle, |field| field.text().to_owned()).unwrap(), "resize-draft");

                for (id, _) in tree.iter_nodes() {
                    let bounds = tree.get_rect(id).unwrap();
                    assert!(
                        bounds.x.is_finite() && bounds.y.is_finite() && bounds.width.is_finite() && bounds.height.is_finite(),
                        "{} {id:?}: {bounds:?}",
                        page.title()
                    );
                    assert!(bounds.width >= 0.0 && bounds.height >= 0.0);
                    if tree.node(id).unwrap().widget().as_any().is::<Flex>() {
                        let content = tree.get_content_size(id).unwrap();
                        for child in tree.children(id) {
                            let widget = tree.node(child).unwrap().widget().as_any();
                            let control = widget.is::<Flex>()
                                || widget.is::<halcyon::widgets::tab_bar::TabBar>()
                                || widget.is::<halcyon::widgets::retained_slot::RetainedSlot>()
                                || widget.is::<Button>()
                                || widget.is::<TextField>()
                                || widget.is::<halcyon::widgets::combo_box::ComboBox>()
                                || widget.is::<halcyon::widgets::spin_box::SpinBox>()
                                || widget.is::<halcyon::widgets::segmented_control::SegmentedControl>();
                            if !control {
                                continue;
                            }
                            let rect = tree.get_rect(child).unwrap();
                            assert!(
                                rect.right() <= content.width + 0.02 && rect.bottom() <= content.height + 0.02,
                                "{} at {width}x{height}: child {child:?} ({}) exceeds its resolved flow: {rect:?} / {content:?}",
                                page.title(),
                                tree.node(child).unwrap().widget().debug_type_name()
                            );
                        }
                    }
                }

                if page == Page::Console && width >= 1440.0 {
                    let description = tree
                        .iter_nodes()
                        .find_map(|(id, node)| {
                            node.widget()
                                .as_any()
                                .downcast_ref::<Label>()
                                .filter(|label| label.text == "Export compressor · Train A")
                                .map(|_| id)
                        })
                        .unwrap();
                    assert!(tree.get_rect(description).unwrap().width >= asset_caption_width, "the full selected equipment caption fits its measured role");
                    let header = tree.parent(description).unwrap();
                    let allocations: Vec<_> = tree
                        .children(header)
                        .into_iter()
                        .map(|id| tree.get_rect(id).unwrap())
                        .filter(|rect| rect.width > 0.0)
                        .collect();
                    for pair in allocations.windows(2) {
                        if pair[0].y == pair[1].y {
                            assert!(pair[0].right() <= pair[1].x);
                        }
                    }
                    let last_readout = tree
                        .iter_nodes()
                        .find_map(|(id, node)| {
                            node.widget()
                                .as_any()
                                .downcast_ref::<halcyon::widgets::readout::ValueReadout>()
                                .filter(|reading| reading.row_caption() == Some("Polytropic eff."))
                                .and_then(|_| tree.get_absolute_paint_rect(id))
                        })
                        .unwrap();
                    let next_heading = tree
                        .iter_nodes()
                        .filter_map(|(id, node)| {
                            node.widget()
                                .as_any()
                                .is::<halcyon::widgets::section_header::SectionHeader>()
                                .then(|| tree.get_absolute_paint_rect(id).unwrap())
                        })
                        .max_by(|a, b| a.y.total_cmp(&b.y))
                        .unwrap();
                    assert!(last_readout.bottom() <= next_heading.y, "readouts and the following section do not collide: {last_readout:?} / {next_heading:?}");
                    for caption in ["Reset", "Apply", "Apply changes"] {
                        let node = tree
                            .iter_nodes()
                            .find_map(|(id, node)| {
                                node.widget()
                                    .as_any()
                                    .downcast_ref::<Button>()
                                    .filter(|button| button.text.as_deref() == Some(caption))
                                    .map(|_| id)
                            })
                            .unwrap();
                        let bounds = tree.get_absolute_paint_rect(node).unwrap();
                        assert!(bounds.x >= 0.0 && bounds.right() <= width && bounds.bottom() <= height - 24.0, "{caption}: {bounds:?}");
                        assert!(bounds.y >= height - 80.0, "{caption} stays at the pane bottom: {bounds:?}");
                        assert_eq!(bounds.height, 26.0);
                    }
                }

                if page == Page::Anatomy && width >= 1440.0 {
                    let mut faces: Vec<_> = tree
                        .iter_nodes()
                        .filter_map(|(id, node)| {
                            let widget = node.widget().as_any();
                            (widget.is::<halcyon::widgets::choice_list::ChoiceList>() || widget.is::<halcyon::widgets::menu_list::MenuList>())
                                .then(|| (id, tree.get_absolute_paint_rect(id).unwrap()))
                        })
                        .collect();
                    faces.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
                    assert_eq!(faces.len(), 2);
                    assert!(faces[0].1.right() < faces[1].1.x);
                    for ((node, face), expected_width) in faces.iter().zip([230.0, 220.0]) {
                        assert_eq!(face.width, expected_width);
                        let trigger = tree
                            .iter_nodes()
                            .filter(|(_, node)| {
                                node.widget().as_any().is::<halcyon::widgets::combo_box::ComboBox>()
                                    || node.widget().as_any().is::<halcyon::widgets::dropdown_menu::DropdownMenu>()
                            })
                            .filter_map(|(id, _)| tree.get_absolute_paint_rect(id))
                            .find(|rect| rect.x == face.x && rect.width == face.width && rect.bottom() < face.y)
                            .expect("the real trigger shares its specimen's exact edges");
                        assert_eq!(trigger.height, 26.0);
                        assert_eq!(face.y - trigger.bottom(), 3.0);
                        if matches!((width, height), (1440.0, 960.0) | (1920.0, 1080.0)) {
                            assert_menu_offer_contained(&tree, *node, *face);
                        }
                    }
                    let event_body = tree
                        .iter_nodes()
                        .filter_map(|(id, node)| {
                            (node.widget().debug_type_name() == "ListViewBody")
                                .then(|| tree.get_absolute_paint_rect(id).unwrap())
                                .filter(|bounds| bounds.width > 0.0 && bounds.x > width * 0.7)
                        })
                        .next()
                        .expect("the actual event list is visible beside the tree");
                    assert!(event_body.right() >= width - 16.0, "event rows use the right edge: {event_body:?}");
                    let segments = tree
                        .iter_nodes()
                        .filter_map(|(id, node)| {
                            node.widget()
                                .as_any()
                                .is::<halcyon::widgets::segmented_control::SegmentedControl>()
                                .then_some(id)
                        })
                        .next()
                        .unwrap();
                    let bounds = tree.get_rect(segments).unwrap();
                    assert!(tree.get_content_size(segments).unwrap().width <= bounds.width + 0.01, "the ordinary Auto/Man/Off control fits its own allocation");
                    let acknowledge = tree
                        .iter_nodes()
                        .find_map(|(id, node)| {
                            node.widget()
                                .as_any()
                                .downcast_ref::<Button>()
                                .filter(|button| button.text.as_deref() == Some("Acknowledge"))
                                .and_then(|_| tree.get_absolute_paint_rect(id))
                                .filter(|bounds| bounds.x > width * 0.65)
                        })
                        .unwrap();
                    assert!(acknowledge.width + 0.01 >= natural_width, "the real warning action preserves caption and padding: {acknowledge:?}");
                }
                if page == Page::Rows && width >= 1440.0 {
                    let unit = tree
                        .iter_nodes()
                        .find_map(|(id, node)| {
                            node.widget()
                                .as_any()
                                .downcast_ref::<halcyon::widgets::combo_box::ComboBox>()
                                .filter(|choice| choice.input_text() == "cm")
                                .map(|_| id)
                        })
                        .unwrap();
                    assert!(tree.get_rect(unit).unwrap().width + 0.01 >= 60.0, "the compact unit choice keeps its authored width");
                    let label = tree
                        .iter_nodes()
                        .find_map(|(id, node)| {
                            node.widget()
                                .as_any()
                                .downcast_ref::<Label>()
                                .filter(|label| label.text == "Controller mode")
                                .map(|_| id)
                        })
                        .unwrap();
                    assert!(tree.get_rect(label).unwrap().width + 0.01 >= caption_width, "the aligned row caption remains readable");
                }
                if page == Page::Density && width >= 1440.0 {
                    let frames: Vec<_> = tree
                        .iter_nodes()
                        .filter_map(|(id, node)| {
                            node.widget().as_any().is::<halcyon::widgets::groupbox::GroupBox>().then(|| {
                                let bounds = tree.get_absolute_paint_rect(id).unwrap();
                                let allocation = tree.get_rect(tree.parent(id).unwrap()).unwrap();
                                assert_eq!(allocation.height, 81.0);
                                bounds
                            })
                        })
                        .collect();
                    assert_eq!(frames.len(), 2);
                    let depth = tree
                        .iter_nodes()
                        .find_map(|(id, node)| {
                            node.widget()
                                .as_any()
                                .downcast_ref::<halcyon::widgets::panel::Panel>()
                                .filter(|panel| panel.title.as_deref() == Some("Depth"))
                                .and_then(|_| tree.get_absolute_paint_rect(id))
                        })
                        .unwrap();
                    assert!(
                        frames.iter().all(|rect| rect.height >= 52.0 && rect.height <= 81.0 && rect.bottom() < depth.y),
                        "both complete two-row frames stay clear of Depth: {frames:?} / {depth:?}"
                    );
                }
                if page == Page::Forms && width >= 1440.0 {
                    let mut scene = halcyon::core::app::RetainedSceneTestHarness::new();
                    let icons = halcyon::core::icons::builtin_registry();
                    scene.frame(&mut tree, root, Constraints::tight(Size::new(width, height)), &theme, &mut text, &icons);
                    for title in ["Change compressor setpoint", "Trip pump P-2150A"] {
                        let close_name = format!("Close {title}");
                        let close = tree
                            .iter_nodes()
                            .find_map(|(id, node)| {
                                node.widget()
                                    .as_any()
                                    .downcast_ref::<Button>()
                                    .filter(|button| button.text.as_deref() == Some(close_name.as_str()))
                                    .map(|_| id)
                            })
                            .unwrap();
                        let frame = tree.parent(close).unwrap();
                        let frame_rect = tree.get_absolute_paint_rect(frame).unwrap();
                        let fragment = scene.local_fragment(tree.widget_id_for_node(frame).unwrap()).unwrap();
                        let title_rect = fragment
                            .iter()
                            .find_map(|node| match node {
                                halcyon::core::scene::SceneNode::Rect(rect) if rect.z_index == 3 => Some(rect.rect.translate(frame_rect.x, frame_rect.y)),
                                _ => None,
                            })
                            .unwrap();
                        let title_clip = fragment
                            .iter()
                            .find_map(|node| match node {
                                halcyon::core::scene::SceneNode::Clip(clip) => Some(clip.rect.translate(frame_rect.x, frame_rect.y)),
                                _ => None,
                            })
                            .unwrap();
                        assert_eq!(title_rect.x, frame_rect.x + 1.0);
                        assert_eq!(title_rect.y, frame_rect.y + 1.0);
                        assert_eq!(title_rect.height, 29.0, "the title allocation stops before the shared bottom rule");
                        let close = tree.get_absolute_paint_rect(close).unwrap();
                        assert_eq!((close.width, close.height), (26.0, 26.0));
                        assert!(close.x > title_clip.right() && close.right() < frame_rect.right() - 1.0);
                    }
                }
            }
        }
    }
}

#[test]
fn control_room_window_fit_inspector_rows_collapse_restore_and_keep_the_actual_draft() {
    let shared = Model::shared(Page::Console);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
    let rows = super::form_columns::inspector_root(&tree);
    let key = commands::NumericKey {
        point:    model::PointId(6),
        property: model::InspectorProperty::Point(model::PointField::Low),
    };
    shared
        .lock()
        .unwrap()
        .input_numeric(key, commands::NumericOrigin::Inspector, "3.".into())
        .unwrap();
    let mut text = FontManagerTextEngine::new();
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    let mut draft = None;
    for theme in [Theme::dark(), Theme::light()] {
        for size in [Size::new(1920.0, 1016.0), Size::new(3008.0, 1566.0)] {
            for (tab, filter, expanded, count) in [
                (0, "", true, None),
                (1, "", true, Some(5)),
                (1, "", false, Some(1)),
                (2, "", true, Some(0)),
                (0, "delay", true, Some(3)),
                (0, "", true, None),
            ] {
                {
                    let mut model = shared.lock().unwrap();
                    model.set_value(model::FieldKey("inspector.tab"), model::Value::Choice(tab)).unwrap();
                    model.set_value(model::FieldKey("inspector.limits"), model::Value::Flag(expanded)).unwrap();
                    model.edit_text(model::FieldKey("inspector.filter"), filter.into()).unwrap();
                }
                let snapshot = shared.lock().unwrap().clone();
                ui.project(&mut tree, &snapshot);
                ticker.begin_frame();
                {
                    let _layout = LayoutAuthorityGuard::enter();
                    layout_tree(&mut tree, root, Constraints::tight(size), &theme, &mut text, None);
                    compute_absolute_positions(&mut tree, root, Point::zero());
                    compute_absolute_paint_rects(&mut tree, root, Point::zero());
                    tree.compute_viewports(root);
                }
                tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, size.width, size.height));
                let children = super::form_columns::inspector_rows(&tree, rows);
                let visible = children.iter().filter(|&&id| tree.get_rect(id).unwrap().width > 0.0).count();
                if let Some(count) = count {
                    assert_eq!(visible, count, "tab {tab} / {filter} / expanded {expanded}");
                }
                for child in children {
                    if tree.get_rect(child).unwrap().width == 0.0 {
                        let mut pending = vec![child];
                        while let Some(node) = pending.pop() {
                            let allocation = tree.get_rect(node).unwrap();
                            assert_eq!((allocation.width, allocation.height), (0.0, 0.0), "a hidden descendant cannot recreate intrinsic extent: {node:?}");
                            assert_ne!(tree.hit_test(0.0, 0.0).map(|hit| hit.widget_id), tree.widget_id_for_node(node));
                            pending.extend(tree.children(node));
                        }
                    }
                }
                let field = tree
                    .iter_nodes()
                    .find_map(|(id, node)| {
                        node.widget()
                            .as_any()
                            .downcast_ref::<TextField>()
                            .filter(|field| inside(&tree, id, rows) && field.text() == "3.")
                            .map(|_| id)
                    })
                    .expect("the same retained partial draft survives filtering and tabs");
                let identity = tree.widget_id_for_node(field).unwrap();
                if let Some(previous) = draft {
                    assert_eq!(identity, previous);
                } else {
                    draft = Some(identity);
                }
            }
        }
    }
}

#[test]
fn control_room_window_fit_inspector_spacing_tracks_retained_density_and_visibility() {
    use halcyon::{
        core::theme::DensityMode,
        widgets::{control_alignment_group::ControlAlignmentGroup, form_row::FormRow},
    };

    fn rect(tree: &WidgetTree, node: NodeId) -> RectF {
        tree.get_absolute_paint_rect(node).unwrap()
    }

    let mut measurements = 0;
    for mut theme in [Theme::dark(), Theme::light()] {
        let shared = Model::shared(Page::Console);
        let actions: Actions = Rc::new(|_| {});
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
        let content = super::form_columns::inspector_root(&tree);
        let key = commands::NumericKey {
            point:    model::PointId(6),
            property: model::InspectorProperty::Point(model::PointField::Low),
        };
        shared
            .lock()
            .unwrap()
            .input_numeric(key, commands::NumericOrigin::Inspector, "3.".into())
            .unwrap();
        let snapshot = shared.lock().unwrap().clone();
        ui.project(&mut tree, &snapshot);
        let draft = tree
            .iter_nodes()
            .find_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<TextField>()
                    .filter(|field| inside(&tree, id, content) && field.text() == "3.")
                    .map(|_| id)
            })
            .unwrap();
        let identity = tree.widget_id_for_node(draft).unwrap();
        let filter = tree
            .iter_nodes()
            .find_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<TextField>()
                    .filter(|field| field.placeholder() == Some("Filter properties"))
                    .map(|_| id)
            })
            .unwrap();
        let wrapper = tree.parent(filter).unwrap();
        let pane = tree.parent(wrapper).unwrap();
        let footer = *tree.children(pane).last().unwrap();
        let groups: Vec<_> = tree
            .iter_nodes()
            .filter_map(|(id, node)| (id != content && inside(&tree, id, content) && node.widget().as_any().is::<ControlAlignmentGroup>()).then_some(id))
            .collect();

        assert_eq!(groups.len(), 6);

        let mut text = FontManagerTextEngine::new();
        let mut ticker = EngineTicker::new(web_time::Instant::now());
        let mut heights = Vec::new();

        for density in [DensityMode::Compact, DensityMode::Regular, DensityMode::Comfortable, DensityMode::Regular] {
            let previous = theme.clone();
            theme.set_density(density);
            tree.invalidate_theme(root, &previous, &theme);
            for size in [Size::new(1920.0, 1016.0), Size::new(1200.0, 704.0)] {
                for (tab, query, expanded, records) in [
                    (0, "", true, true),
                    (1, "", true, false),
                    (0, "delay", false, false),
                    (0, "no matching property", true, false),
                    (0, "", false, false),
                    (2, "", true, false),
                    (0, "", true, true),
                ] {
                    let mut model = shared.lock().unwrap();
                    model.set_value(model::FieldKey("inspector.tab"), model::Value::Choice(tab)).unwrap();
                    model.set_value(model::FieldKey("inspector.limits"), model::Value::Flag(expanded)).unwrap();
                    for name in ["inspector.calibration", "inspector.maintenance"] {
                        model.set_value(model::FieldKey(name), model::Value::Flag(records)).unwrap();
                    }

                    model.edit_text(model::FieldKey("inspector.filter"), query.into()).unwrap();
                    drop(model);
                    let snapshot = shared.lock().unwrap().clone();
                    ui.project(&mut tree, &snapshot);
                    ui.project_theme(&mut tree, &theme, &snapshot);

                    ticker.begin_frame();
                    {
                        let _layout = LayoutAuthorityGuard::enter();
                        layout_tree(&mut tree, root, Constraints::tight(size), &theme, &mut text, None);
                        compute_absolute_positions(&mut tree, root, Point::zero());
                        compute_absolute_paint_rects(&mut tree, root, Point::zero());
                        tree.compute_viewports(root);
                    }
                    tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, size.width, size.height));

                    let field_rect = rect(&tree, filter);
                    let filter_rect = rect(&tree, wrapper);
                    super::form_columns::close(field_rect.y - filter_rect.y, 6.0);
                    super::form_columns::close(filter_rect.bottom() - field_rect.bottom(), 6.0);
                    super::form_columns::close(field_rect.x - filter_rect.x, 12.0);
                    super::form_columns::close(filter_rect.right() - field_rect.right(), 12.0);
                    super::form_columns::close(field_rect.height, theme.geometry.text_field.height);
                    let footer_rect = rect(&tree, footer);
                    assert!(footer_rect.height >= 40.0 && footer_rect.bottom() <= size.height + 0.03);
                    for button in tree.children(footer) {
                        assert_eq!(rect(&tree, button).intersection(&footer_rect), Some(rect(&tree, button)));
                    }

                    let siblings = tree.children(content);
                    let mut common_start = None;
                    for (index, &group) in groups.iter().enumerate() {
                        let padding = tree.parent(group).unwrap();
                        let body = tree.parent(padding).unwrap();
                        let allocation = rect(&tree, padding);
                        let group_rect = rect(&tree, group);
                        if group_rect.width == 0.0 || group_rect.height == 0.0 {
                            assert_eq!((allocation.width, allocation.height), (0.0, 0.0), "absent body contributes no edge padding");
                            assert_eq!((rect(&tree, body).width, rect(&tree, body).height), (0.0, 0.0));
                            continue;
                        }

                        super::form_columns::close(group_rect.y - allocation.y, 6.0);
                        super::form_columns::close(allocation.bottom() - group_rect.bottom(), 6.0);
                        let position = siblings.iter().position(|&id| id == body).unwrap();
                        let header = rect(&tree, siblings[position - 1]);
                        super::form_columns::close(group_rect.y - header.bottom(), 6.0);
                        if position == 1 {
                            super::form_columns::close(header.y - field_rect.bottom(), 6.0);
                        }

                        let row_padding = if index == 0 { 1.0 } else { 4.0 };
                        let mut last_body = None;
                        for slot in tree.children(group).into_iter().filter(|&id| rect(&tree, id).height > 0.0) {
                            let row = tree.children(slot)[0];
                            assert!(tree.node(row).unwrap().widget().as_any().is::<FormRow>());
                            let editor = tree.children(row)[1];
                            let row_rect = rect(&tree, row);
                            let editor_rect = rect(&tree, editor);
                            super::form_columns::close(editor_rect.y - row_rect.y, row_padding);
                            super::form_columns::close(row_rect.bottom() - editor_rect.bottom(), row_padding);

                            for (control, node) in tree.iter_nodes().filter(|(id, _)| inside(&tree, *id, editor)) {
                                let widget = node.widget().as_any();
                                if widget.is::<TextField>()
                                    || widget.is::<halcyon::widgets::combo_box::ComboBox>()
                                    || widget.is::<halcyon::widgets::checkbox::Checkbox>()
                                    || widget.is::<halcyon::widgets::slider::Slider>()
                                {
                                    let control_rect = rect(&tree, control);
                                    assert!(
                                        control_rect.x >= editor_rect.x - 0.03
                                            && control_rect.y >= editor_rect.y - 0.03
                                            && control_rect.right() <= editor_rect.right() + 0.03
                                            && control_rect.bottom() <= editor_rect.bottom() + 0.03,
                                        "actual control stays within its final row body: {control_rect:?} in {editor_rect:?}"
                                    );
                                }
                            }

                            if let Some(start) = common_start {
                                super::form_columns::close(editor_rect.x, start);
                            } else {
                                common_start = Some(editor_rect.x);
                            }

                            last_body = Some(editor_rect);
                        }
                        let last = last_body.unwrap();
                        assert!(
                            (allocation.bottom() - last.bottom() - 6.0 - row_padding).abs() < 0.03,
                            "body edge: group {index}, {density:?}, {size:?}, tab {tab}, query {query:?}; wrapper {allocation:?}, group {group_rect:?}, last body {last:?}"
                        );
                        if let Some(next) = siblings[position + 1..].iter().copied().find(|&id| rect(&tree, id).height > 0.0) {
                            assert!(
                                (rect(&tree, next).y - last.bottom() - 6.0 - row_padding).abs() < 0.03,
                                "following band: group {index}, {density:?}, {size:?}, tab {tab}, query {query:?}; wrapper {allocation:?}, last body {last:?}, next {:?}",
                                rect(&tree, next)
                            );
                        }
                    }

                    for caption in ["Last checked 2026-10-12 · sample record", "Next review 2027-04 · sample record"] {
                        let label = tree
                            .iter_nodes()
                            .find_map(|(id, node)| node.widget().as_any().downcast_ref::<Label>().filter(|label| label.text == caption).map(|_| id))
                            .unwrap();
                        let row = tree.parent(label).unwrap();
                        let padded = tree.parent(row).unwrap();
                        let row_rect = rect(&tree, row);
                        let padded_rect = rect(&tree, padded);
                        if row_rect.height > 0.0 {
                            super::form_columns::close(row_rect.y - padded_rect.y, 6.0);
                            super::form_columns::close(padded_rect.bottom() - row_rect.bottom(), 6.0);
                        } else {
                            assert_eq!((padded_rect.width, padded_rect.height), (0.0, 0.0));
                        }
                    }

                    let mut focus = halcyon::core::event::FocusManager::new();
                    focus.rebuild_focus_chain(&tree, root);
                    let hidden_roots = super::form_columns::inspector_rows(&tree, content)
                        .into_iter()
                        .chain(groups.iter().map(|&group| tree.parent(tree.parent(group).unwrap()).unwrap()));
                    for slot in hidden_roots {
                        let allocation = tree.get_rect(slot).unwrap();
                        if allocation.width == 0.0 || allocation.height == 0.0 {
                            let mut pending = vec![slot];
                            while let Some(id) = pending.pop() {
                                let allocation = tree.get_rect(id).unwrap();
                                let identity = tree.widget_id_for_node(id).unwrap();
                                assert_eq!((allocation.width, allocation.height), (0.0, 0.0));
                                assert!(!focus.focus_chain().contains(&identity));
                                assert_ne!(tree.hit_test(0.0, 0.0).map(|hit| hit.widget_id), Some(identity));
                                pending.extend(tree.children(id));
                            }
                        }
                    }

                    assert_eq!(tree.widget_id_for_node(draft), Some(identity));
                    assert_eq!(tree.node(draft).unwrap().widget().as_any().downcast_ref::<TextField>().unwrap().text(), "3.");
                    measurements += 1;
                }
            }
            heights.push(rect(&tree, filter).height);
        }
        assert!(heights[0] < heights[1] && heights[1] < heights[2]);
        super::form_columns::close(heights[1], heights[3]);
    }

    assert_eq!(measurements, 112);
}

#[test]
fn control_room_window_fit_hidden_inspector_controls_leave_keyboard_navigation() {
    let shared = Model::shared(Page::Console);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
    shared
        .lock()
        .unwrap()
        .set_value(model::FieldKey("inspector.tab"), model::Value::Choice(1))
        .unwrap();
    let snapshot = shared.lock().unwrap().clone();
    ui.project(&mut tree, &snapshot);
    let mut text = FontManagerTextEngine::new();
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    ticker.begin_frame();
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), &Theme::dark(), &mut text, None);
        compute_absolute_positions(&mut tree, root, Point::zero());
        compute_absolute_paint_rects(&mut tree, root, Point::zero());
    }
    let rows = super::form_columns::inspector_root(&tree);
    let hidden = tree
        .iter_nodes()
        .find_map(|(id, node)| {
            (node.widget().as_any().is::<halcyon::widgets::combo_box::ComboBox>() && inside(&tree, id, rows) && tree.get_rect(id).unwrap().width == 0.0)
                .then_some(node.id())
        })
        .unwrap();
    let mut focus = halcyon::core::event::FocusManager::new();
    focus.rebuild_focus_chain(&tree, root);
    assert!(!focus.focus_chain().contains(&hidden), "zero-allocation hidden Inspector controls must not remain Tab targets");

    // The branch fact takes effect before another layout. Returning to the
    // original page makes this same mounted ComboBox eligible again.
    for (tab, eligible) in [(0, true), (1, false), (2, false), (0, true)] {
        shared
            .lock()
            .unwrap()
            .set_value(model::FieldKey("inspector.tab"), model::Value::Choice(tab))
            .unwrap();
        let snapshot = shared.lock().unwrap().clone();
        ui.project(&mut tree, &snapshot);
        focus.rebuild_focus_chain(&tree, root);
        assert_eq!(focus.focus_chain().contains(&hidden), eligible);
        assert_eq!(focus.focused(), None, "showing a branch grants no focus");
        assert!(tree.find_node_by_widget_id(hidden).is_some());
    }
}

#[test]
fn control_room_window_fit_structural_hide_keeps_the_actual_numeric_draft() {
    use halcyon::{
        core::{
            event::{FusedInputEvent, InteractionDomainState, KeyboardAuthorityMode, Modifiers, WindowId},
            event_router::EventRouter,
        },
        runtime::{actions::ActionId, binding_registry::BindingRegistry},
    };
    let shared = Model::shared(Page::Console);
    let observed = Rc::new(std::cell::RefCell::new(Vec::new()));
    let output = observed.clone();
    let actions: Actions = Rc::new(move |command| output.borrow_mut().push(command));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
    let rows = super::form_columns::inspector_root(&tree);
    let key = commands::NumericKey {
        point:    model::PointId(6),
        property: model::InspectorProperty::Point(model::PointField::Low),
    };
    shared
        .lock()
        .unwrap()
        .input_numeric(key, commands::NumericOrigin::Inspector, "3.".into())
        .unwrap();
    let snapshot = shared.lock().unwrap().clone();
    ui.project(&mut tree, &snapshot);
    let field = tree
        .iter_nodes()
        .find_map(|(id, node)| {
            node.widget()
                .as_any()
                .downcast_ref::<TextField>()
                .filter(|field| inside(&tree, id, rows) && field.text() == "3.")
                .map(|_| id)
        })
        .unwrap();
    let identity = tree.widget_id_for_node(field).unwrap();
    let handle = tree.widget_handle::<TextField>(field).unwrap();
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    ticker.begin_frame();
    let mut text = FontManagerTextEngine::new();
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), &Theme::dark(), &mut text, None);
    }
    let mut state = InteractionDomainState::new();
    let mut router = EventRouter::new();
    router.request_focus_for_widget(&mut tree, identity, &mut state);
    assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), &mut state, &mut text, None));
    assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);
    observed.borrow_mut().clear();
    shared.lock().unwrap().edit_text(model::FieldKey("inspector.filter"), "delay".into()).unwrap();
    let snapshot = shared.lock().unwrap().clone();
    ui.project(&mut tree, &snapshot);
    router.route_input_event(
        &mut tree,
        FusedInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time:      web_time::Instant::now(),
            text:      "7".into(),
            modifiers: Modifiers::default(),
        },
        Some(root),
        &mut text,
        None,
        &mut state,
        &mut BindingRegistry::new(),
    );
    assert_eq!(state.focus_manager.focused(), None);
    assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
    assert!(observed.borrow().is_empty(), "structural hiding leaves the provider's raw draft intact without an Escape request");
    assert_eq!(tree.read_widget(&handle, |field| field.text().to_owned()).unwrap(), "3.");
    shared.lock().unwrap().edit_text(model::FieldKey("inspector.filter"), String::new()).unwrap();
    let snapshot = shared.lock().unwrap().clone();
    ui.project(&mut tree, &snapshot);
    let mut focus = halcyon::core::event::FocusManager::new();
    focus.rebuild_focus_chain(&tree, root);
    assert!(focus.focus_chain().contains(&identity));
    assert_eq!(tree.widget_id_for_node(field), Some(identity));
    assert_eq!(tree.read_widget(&handle, |field| field.text().to_owned()).unwrap(), "3.");
}

#[test]
fn control_room_window_choices_match_their_actual_trigger_width() {
    assert_eq!(ui::choice_policy().resolve_width(60.0, 150.0), 60.0);
    assert_eq!(ui::choice_policy().resolve_width(116.0, 150.0), 116.0);
}
