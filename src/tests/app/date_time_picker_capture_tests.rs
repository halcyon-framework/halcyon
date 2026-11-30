use super::*;
use crate::core::layout::FlexParams;
use crate::model::{date_time::DateTimeSelection, date_value::DateValue};
use crate::widgets::tabular_view::{
    column::{Column, ColumnId},
    data_adapter::{
        CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode,
        ValueState,
    },
    row::RowId,
};
use crate::widgets::{
    combo_box::ComboBox, date_time_picker::DateTimePicker, flex::Flex, list_view::ListView,
    scroll_area::ScrollArea,
};

fn value() -> DateTimeSelection {
    DateTimeSelection::Date(DateValue::new(2026, 11, 29).unwrap())
}

struct Rows([RowId; 1]);
impl DataSource for Rows {
    fn row_ids(&self) -> &[RowId] {
        &self.0
    }
    fn extent(&self) -> Extent {
        Extent::Exact(1)
    }
    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }
    fn read_cell(&self, _: RowId, col: ColumnId) -> ValueState<CellValue> {
        ValueState::Ready(if col.raw() == 2 {
            CellValue::DateTime(value())
        } else {
            CellValue::String("Normal".into())
        })
    }
    fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
        CellCapabilities {
            editable: true,
            committable: true,
            ..Default::default()
        }
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        Vec::new()
    }
}

struct DateScreen {
    host: ScreenHost,
    nodes: Rc<Cell<Option<[NodeId; 2]>>>,
    commits: Rc<Cell<usize>>,
}
impl Screen for DateScreen {
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::row().with_spacing(8.0)));
        let mut list = ListView::new(Rows([RowId::from_raw(19)]));
        list.add_column_raw("Priority", Column::with_id(ColumnId::from_raw(1), 120.0));
        list.add_column_raw("Due", Column::with_id(ColumnId::from_raw(2), 180.0));
        list.set_column_combo_options(
            ColumnId::from_raw(1),
            vec![("Normal".into(), "Normal".into())],
        );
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

        let form = cx
            .tree
            .add_child(root, Box::new(ScrollArea::new_unwired()), None, 0);
        cx.tree.set_flex(form, FlexParams::fixed(300.0));
        let fields = cx
            .tree
            .add_child(form, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        cx.tree
            .node_mut(form)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(fields);
        cx.tree.add_child(
            fields,
            Box::new(ComboBox::simple(vec!["Rust".into()])),
            None,
            0,
        );
        let commits = self.commits.clone();
        let date = cx.tree.add_child(
            fields,
            Box::new(
                DateTimePicker::new(value())
                    .unwrap()
                    .with_width(141.0)
                    .on_commit(move |_| commits.set(commits.get() + 1)),
            ),
            None,
            0,
        );
        self.nodes.set(Some([body, date]));
        &mut self.host
    }
    fn handle_input(&mut self, _: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
        false
    }
}

fn frame(
    f: &mut BrowserInputOrderFixture,
    retained: &mut RetainedSceneTestHarness,
) -> RetainedSceneTestFrame {
    f.tree.process_composite_choice_work(
        &mut f.router,
        f.domains.primary_state_mut(),
        &mut f.text,
        0,
    );
    retained.frame_with_appearance(
        &mut f.tree,
        f.root,
        Constraints::tight(Size::new(900.0, 600.0)),
        &Theme::light(),
        &mut f.text,
        &crate::core::icons::builtin_registry(),
        &f.domains,
        WindowId::PRIMARY,
    )
}

fn admitted(
    f: &mut BrowserInputOrderFixture,
    retained: &mut RetainedSceneTestHarness,
) -> RetainedSceneTestFrame {
    // The same bounded Phase-2 demand as App; no extra input or forced dirtiness.
    let mut published = None;
    for _ in 0..6 {
        let next = frame(f, retained);
        let resident_pending = f.tree.has_pending_composite_choice_work();
        println!(
            "date frame: scene={} layout_deferred={} resident_pending={}",
            next.scene_built, next.needs_next_frame, resident_pending
        );
        if next.scene_built {
            assert!(
                !next.needs_next_frame,
                "a current resident manifest must not discard independent completed scene output"
            );
            published = Some(next);
        } else if next.needs_next_frame {
            continue;
        }
        if !resident_pending {
            return published.expect("actual admitted changed scene");
        }
    }
    panic!("current resident manifest did not settle through ordinary frame demand");
}

fn pointer(f: &mut BrowserInputOrderFixture, pos: Point, down: bool, time: Instant) {
    dispatch_physical_raw(
        &mut f.app,
        &mut f.tree,
        &mut f.router,
        f.domains.primary_state_mut(),
        &mut f.fusion,
        &mut f.text,
        RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time,
            position: pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            state: if down {
                crate::core::event::RawButtonState::Pressed
            } else {
                crate::core::event::RawButtonState::Released
            },
        },
    );
}

fn click(f: &mut BrowserInputOrderFixture, point: Point, time: &mut Instant) {
    *time += std::time::Duration::from_secs(1);
    pointer(f, point, true, *time);
    pointer(
        f,
        point,
        false,
        *time + std::time::Duration::from_millis(20),
    );
}

fn caption(nodes: &[SceneNode], label: &str) -> Option<Point> {
    for node in nodes {
        match node {
            SceneNode::Text(text) if text.text == label => {
                return Some(Point::new(text.position.x + 8.0, text.position.y + 6.0));
            }
            SceneNode::RetainedFragment(node) => {
                if let Some(point) = caption(&node.children, label) {
                    return Some(point);
                }
            }
            SceneNode::Clip(node) => {
                if let Some(point) = caption(&node.children, label) {
                    return Some(point);
                }
            }
            SceneNode::Scroll(node) => {
                if let Some(point) = caption(&node.children, label) {
                    return Some(point);
                }
            }
            SceneNode::Layer(node) => {
                if let Some(point) = caption(&node.children, label) {
                    return Some(point);
                }
            }
            _ => {}
        }
    }
    None
}

fn caption_color(nodes: &[SceneNode], label: &str) -> Option<crate::core::scene::Color> {
    for node in nodes {
        let result = match node {
            SceneNode::Text(text) if text.text == label => Some(text.color),
            SceneNode::RetainedFragment(node) => caption_color(&node.children, label),
            SceneNode::Clip(node) => caption_color(&node.children, label),
            SceneNode::Scroll(node) => caption_color(&node.children, label),
            SceneNode::Layer(node) => caption_color(&node.children, label),
            _ => None,
        };
        if result.is_some() {
            return result;
        }
    }
    None
}

#[test]
fn date_time_picker_app_deferred_availability_retires_open_input_and_preserves_same_mount() {
    use crate::core::event::UiInteractionPolicy;
    for policy in [
        UiInteractionPolicy::NavigationAndCapture,
        UiInteractionPolicy::PointerDriven,
    ] {
        let mut f = BrowserInputOrderFixture::new();
        f.domains = InteractionDomains::with_ui_interaction_policy(policy);
        f.browser.session = None;
        let nodes = Rc::new(Cell::new(None));
        let commits = Rc::new(Cell::new(0));
        f.app.push_screen(Box::new(DateScreen {
            host: ScreenHost::new(),
            nodes: nodes.clone(),
            commits: commits.clone(),
        }));
        f.app.rebuild_active_view(&mut f.tree);
        let [_, date] = nodes.get().unwrap();
        let owner = f.tree.node(date).unwrap().id;
        let mount = f.tree.concrete_mount(owner).unwrap();
        let mut retained = RetainedSceneTestHarness::new();
        let _ = admitted(&mut f, &mut retained);
        let original_rect = f.tree.get_absolute_paint_rect(date).unwrap();
        let trigger = Point::new(
            original_rect.x + original_rect.width - 8.0,
            original_rect.y + original_rect.height * 0.5,
        );
        let mut time = Instant::now();
        click(&mut f, trigger, &mut time);
        let opened = admitted(&mut f, &mut retained);
        click(
            &mut f,
            caption(&opened.scene_root, "30").expect("actual calendar day"),
            &mut time,
        );
        let opened = admitted(&mut f, &mut retained);
        let working = f
            .tree
            .node(date)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<DateTimePicker>()
            .unwrap()
            .working();
        assert_ne!(working, value());
        let cancel = caption(&opened.scene_root, "Cancel").unwrap();
        time += std::time::Duration::from_secs(1);
        pointer(&mut f, cancel, true, time);
        assert_eq!(
            f.domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE),
            Some(owner)
        );
        f.tree.request_widget_enabled(date, false).unwrap();
        assert!(
            f.tree
                .node(date)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<DateTimePicker>()
                .unwrap()
                .is_enabled(),
            "request is deferred, not an immediate setter"
        );
        let result = crate::core::widget_availability::apply_pending_widget_availability(
            &mut f.tree,
            &mut f.router,
            &mut f.fusion,
            f.domains.primary_state_mut(),
            &mut f.app.context.registry.binding_registry,
            &mut f.text,
        );
        assert_eq!(result.changed, [owner]);
        assert!(result.rejected.is_empty());
        let picker = f
            .tree
            .node(date)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<DateTimePicker>()
            .unwrap();
        assert!(!picker.is_enabled());
        assert!(!picker.focusable());
        assert!(!picker.capture_eligible());
        assert!(!picker.window_popup_open());
        assert_eq!(picker.value(), value());
        assert_eq!(picker.working(), working);
        assert!(
            f.domains
                .primary_state()
                .pointer_capture_manager
                .active_pointers()
                .is_empty()
        );
        assert_ne!(
            f.domains.primary_state().focus_manager.focused(),
            Some(owner)
        );
        assert_eq!(
            f.domains.primary_state().keyboard_mode,
            KeyboardAuthorityMode::Navigation
        );
        pointer(
            &mut f,
            cancel,
            false,
            time + std::time::Duration::from_millis(20),
        );
        let disabled = admitted(&mut f, &mut retained);
        assert!(caption(&disabled.scene_root, "Cancel").is_none());
        assert_eq!(
            caption_color(&retained.local_fragment(owner).unwrap(), "2026-11-29 · draft"),
            Some(Theme::light().colors.typography.muted.into())
        );
        assert_eq!(f.tree.get_absolute_paint_rect(date), Some(original_rect));
        click(&mut f, trigger, &mut time);
        f.router
            .request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
        assert_ne!(
            f.domains.primary_state().focus_manager.focused(),
            Some(owner)
        );
        assert!(
            !f.tree
                .node(date)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<DateTimePicker>()
                .unwrap()
                .window_popup_open()
        );
        assert_eq!(commits.get(), 0);
        let disabled_focus = f.domains.primary_state().focus_manager.focused();
        f.tree.request_widget_enabled(date, true).unwrap();
        let result = crate::core::widget_availability::apply_pending_widget_availability(
            &mut f.tree,
            &mut f.router,
            &mut f.fusion,
            f.domains.primary_state_mut(),
            &mut f.app.context.registry.binding_registry,
            &mut f.text,
        );
        assert_eq!(result.changed, [owner]);
        assert_eq!(
            f.domains.primary_state().focus_manager.focused(),
            disabled_focus
        );
        assert_eq!(f.tree.concrete_mount(owner).as_ref(), Some(&mount));
        let picker = f
            .tree
            .node(date)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<DateTimePicker>()
            .unwrap();
        assert!(picker.is_enabled());
        assert!(!picker.window_popup_open());
        assert_eq!(picker.working(), working);
        click(&mut f, trigger, &mut time);
        let reopened = admitted(&mut f, &mut retained);
        click(
            &mut f,
            caption(&reopened.scene_root, "Cancel").unwrap(),
            &mut time,
        );
        let _ = admitted(&mut f, &mut retained);
        assert_eq!(
            f.tree
                .node(date)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<DateTimePicker>()
                .unwrap()
                .working(),
            value()
        );
        assert_eq!(commits.get(), 0);
    }
    let disabled = DateTimePicker::new(value()).unwrap().with_enabled(false);
    assert!(!disabled.is_enabled());
    assert_eq!(disabled.value(), value());
}

#[test]
fn date_time_picker_app_repeated_inspector_open_cancel_publishes_without_further_input() {
    let mut f = BrowserInputOrderFixture::new();
    f.domains = InteractionDomains::new();
    f.browser.session = None;
    let nodes = Rc::new(Cell::new(None));
    let commits = Rc::new(Cell::new(0));
    f.app.push_screen(Box::new(DateScreen {
        host: ScreenHost::new(),
        nodes: nodes.clone(),
        commits: commits.clone(),
    }));
    f.app.rebuild_active_view(&mut f.tree);
    let [body, standalone] = nodes.get().unwrap();
    let mut retained = RetainedSceneTestHarness::new();
    let _ = admitted(&mut f, &mut retained);
    assert!(
        !f.tree.has_pending_composite_choice_work(),
        "cold settlement leaves no manifest wake demand"
    );
    let resident = f
        .tree
        .children(body)
        .into_iter()
        .find(|node| {
            f.tree
                .node(*node)
                .unwrap()
                .widget
                .as_any()
                .is::<DateTimePicker>()
        })
        .expect("real resident DateTimePicker");
    let mount = f
        .tree
        .concrete_mount(f.tree.node(standalone).unwrap().id)
        .unwrap();
    let mut time = Instant::now();
    for editor in [
        standalone, standalone, standalone, resident, standalone, resident, standalone,
    ] {
        let owner = f.tree.node(editor).unwrap().id;
        let rect = f.tree.get_absolute_paint_rect(editor).unwrap();
        click(
            &mut f,
            Point::new(rect.x + rect.width - 8.0, rect.y + rect.height * 0.5),
            &mut time,
        );
        assert_eq!(
            f.domains.primary_state().focus_manager.focused(),
            Some(owner)
        );
        assert_eq!(
            f.domains.primary_state().keyboard_mode,
            KeyboardAuthorityMode::Capture
        );
        assert!(
            f.tree
                .node(editor)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<DateTimePicker>()
                .unwrap()
                .window_popup_open()
        );
        let opened = admitted(&mut f, &mut retained);
        assert!(
            opened.scene_built,
            "accepted Date Capture must publish its popup without another input"
        );
        let cancel = caption(&opened.scene_root, "Cancel").expect("actual visible popup Cancel");
        assert!(
            !f.tree.has_pending_composite_choice_work(),
            "open settlement leaves no manifest wake demand"
        );
        click(&mut f, cancel, &mut time);
        assert!(
            !f.tree
                .node(editor)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<DateTimePicker>()
                .unwrap()
                .window_popup_open()
        );
        assert_eq!(
            f.domains.primary_state().keyboard_mode,
            KeyboardAuthorityMode::Navigation
        );
        assert!(
            f.domains
                .primary_state()
                .pointer_capture_manager
                .active_pointers()
                .is_empty()
        );
        let closed = admitted(&mut f, &mut retained);
        assert!(
            closed.scene_built,
            "Cancel must withdraw the published popup without another input"
        );
        assert!(caption(&closed.scene_root, "Cancel").is_none());
        assert!(
            !f.tree.has_pending_composite_choice_work(),
            "closed settlement leaves no manifest wake demand"
        );
        assert_eq!(f.tree.concrete_mount(mount.owner()).as_ref(), Some(&mount));
    }
    assert_eq!(
        commits.get(),
        0,
        "repeated Cancel and switching editors never commit"
    );
}
