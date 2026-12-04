use super::super::app::todo_theme;
use super::super::model::{DateFilter, Edit, Planner, SortField, StatusFilter, TaskId};
use super::super::views::inspector::TaskForm;
use super::super::views::projects::{mount_projects, scope_for_node};
use super::super::views::tasks::{TaskSource, mount_task_list, sort_field, sort_key};
use super::super::views::mounted_mut;
use super::overlays::{
    APPLY, CANCEL, DELETE, NEW_TASK, SET_COMPLETED, TASK_ACTIONS, MenuCommand, NewTask,
    PlannerMenu, TaskActionSubject, TaskCommand, TaskContextMenu, TaskTargets, ThemeChoice, confirm_delete,
};
use chrono::Local;
use halcyon::core::app::{Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::composition::{ListViewMount, build, flex, mount, widget};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::icon::IconId;
use halcyon::core::layout::{Alignment, EdgeInsets, FlexParams, Justification};
use halcyon::core::math::Point;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::{NodeId, WidgetHandle, WidgetTree};
use halcyon::engines::cell_source::Severity;
use halcyon::model::dialog::DialogHandle;
use halcyon::model::form_binder::{FormBinder, ValueSlot};
use halcyon::prelude::{Button, Flex, Label, TextField};
use halcyon::runtime::actions::{
    ActionClaim, ActionContinuation, ActionDefinition, ActionExposure, ActionFacts, ActionId,
    ActionOutcome, ActionProviderId, ActionRefusal, ActionRequest, ActionSubject, ActionTarget,
};
use halcyon::widgets::divider::Divider;
use halcyon::widgets::dropdown_menu::DropdownMenu;
use halcyon::widgets::flex_spacer::FlexSpacer;
use halcyon::widgets::list_view::{ListView, RowId};
use halcyon::widgets::progress_bar::ProgressBar;
use halcyon::widgets::readout::LabelValueReadout;
use halcyon::widgets::segmented_control::{Segment, SegmentedControl};
use halcyon::widgets::split_pane::{
    SplitPane, SplitPaneDividerVisibility, SplitPaneInteractionPolicy,
};
use halcyon::widgets::tabular_view::data_adapter::{OrderRevision, SortOperation};
use halcyon::widgets::tabular_view::intents::SortDirection;
use halcyon::widgets::tooltip_host::TooltipHost;
use halcyon::widgets::tree_view::TreeView;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const VISIBLE_DIVIDER: SplitPaneInteractionPolicy = SplitPaneInteractionPolicy {
    divider_visibility: SplitPaneDividerVisibility::OnInteraction,
};

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "inspector_tests.rs"]
mod inspector_tests;

#[cfg(test)]
mod context_tests {
    use super::*;
    use halcyon::core::app::{AppContext, ModalStack, NavCommand, ScreenStack};
    use halcyon::core::event::{
        Event, EventPhase, KeyCode, KeyEvent, KeyboardAuthorityMode, Modifiers, PhysicalKeyCode,
    };
    use halcyon::core::widget::EventContext;

    fn flush(todo: &mut TodoScreen, cx: &mut ScreenContext<'_>, tree: &mut WidgetTree) {
        let mut settlement = ScreenContext::new(&mut *cx.app, &mut *cx.screens,
            &mut *cx.modals, Some(tree));
        todo.flush_pending_actions(&mut settlement);
    }

    #[test]
    fn confirmed_deletion_refreshes_real_selection_before_the_same_footer_projection() {
        let mut todo = TodoScreen::new();
        let mut app = AppContext::new(todo_theme(false));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        {
            let mut cx = ScreenFrameContext {
                app: &mut app,
                tree: &mut tree,
                parent_node: root,
            };
            let _ = todo.build(&mut cx);
        }
        let mounted = todo.mounted.as_mut().unwrap();
        let host = tree.resolve_widget(mounted.tasks.handle()).unwrap();
        let body = mounted.tasks.body_node(&tree).unwrap();
        let status = mounted.status.clone();
        // Normal ListView interaction policy, not a second selection owner.
        let owner = tree.widget_id_for_node(host).unwrap();
        let tree_ptr = &mut tree as *mut WidgetTree;
        let mut event_cx = EventContext::new(
            owner,
            tree_ptr,
            0,
            std::ptr::null_mut(),
            None,
            None,
            false,
            false,
            KeyboardAuthorityMode::Navigation,
        );
        let event = Event::Key(KeyEvent {
            key_code: KeyCode::Home,
            physical_key: PhysicalKeyCode::Unknown,
            is_down: true,
            is_repeat: false,
            modifiers: Modifiers::default(),
            text: None,
        });
        assert!(tree.node_mut(host).unwrap().widget_mut().handle_event(
            &mut event_cx,
            &event,
            EventPhase::Target
        ));
        assert_eq!(
            tree.read_widget(mounted.tasks.handle(), ListView::selection_count)
                .unwrap(),
            1
        );
        let selected = tree
            .read_widget(mounted.tasks.handle(), ListView::focused_row)
            .unwrap()
            .unwrap();
        mounted.project(&mut tree, &todo.model, "");
        assert!(
            tree.read_widget(&status, |l| l.text.starts_with("1 task selected"))
                .unwrap()
        );
        assert!(todo.model.borrow_mut().delete(TaskId(selected.raw())));
        // Exactly one call: no layout/second update may conceal a stale count or dead focus.
        mounted.project(&mut tree, &todo.model, "Task deleted.");
        assert_eq!(
            tree.read_widget(mounted.tasks.handle(), ListView::selection_count)
                .unwrap(),
            0
        );
        assert_eq!(
            tree.read_widget(mounted.tasks.handle(), ListView::focused_row)
                .unwrap(),
            None
        );
        assert_eq!(
            tree.read_widget(&status, |l| l.text.clone()).unwrap(),
            "0 tasks selected · Task deleted."
        );
        assert_eq!(
            tree.read_widget(&mounted.counts[0], |r| r.value().to_owned())
                .unwrap(),
            "71"
        );
        assert_eq!(tree.resolve_widget(mounted.tasks.handle()).unwrap(), host);
        assert_eq!(mounted.tasks.body_node(&tree).unwrap(), body);
    }

    #[test]
    fn typed_form_cancel_retires_pending_action_binding_metadata() {
        let mut todo = TodoScreen::new();
        let mut app = AppContext::new(todo_theme(false));
        let (mut screens, mut modals) = (ScreenStack::new(), ModalStack::new());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let id = TaskId(1);
        todo.inspected = Some(id);
        assert!(todo.model.borrow_mut().edit(id, Edit::Title("Initial draft".into())));
        { let mut cx = ScreenFrameContext { app: &mut app, tree: &mut tree, parent_node: root };
          let _ = todo.build(&mut cx); }
        let retired = todo.mounted.as_ref().unwrap().new_inspector_commands.unwrap();
        let form = todo.mounted.as_ref().unwrap().inspector.as_ref().unwrap().root;
        let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, Some(&mut tree));
        todo.settle(&mut cx, Intent::Cancel(id));
        todo.flush_pending_actions(&mut cx);
        let mounted = todo.mounted.as_ref().unwrap();
        assert!(mounted.new_inspector_commands.is_none());
        assert_eq!(mounted.inspector.as_ref().unwrap().root, form);
        assert!(retired.into_iter().all(|node| cx.tree.as_deref().unwrap().node(node).is_none()));
        assert!(!todo.model.borrow().has_draft(id));
    }

    #[test]
    fn footer_recipes_preserve_live_handles_counts_projection_and_wrap() {
        use halcyon::core::app::build_scene;
        use halcyon::core::event::KeyboardAuthorityMode;
        use halcyon::core::layout::Constraints;
        use halcyon::core::math::Size;
        use halcyon::core::scene::{SceneGraph, SceneNode};
        use halcyon::core::transition::TransitionLayer;
        use halcyon::core::layout_transition::ActiveLayoutTransitions;
        use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;

        fn captions(nodes: &[SceneNode], output: &mut Vec<String>) {
            for node in nodes {
                match node {
                    SceneNode::Text(text) => output.push(text.text.clone()),
                    SceneNode::RetainedFragment(fragment) => captions(&fragment.children, output),
                    SceneNode::Clip(clip) => captions(&clip.children, output),
                    SceneNode::Layer(layer) => captions(&layer.children, output),
                    SceneNode::Scroll(scroll) => captions(&scroll.children, output),
                    _ => {}
                }
            }
        }
        let mut todo = TodoScreen::new();
        let mut app = AppContext::new(todo_theme(false));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        { let mut cx = ScreenFrameContext { app: &mut app, tree: &mut tree, parent_node: root };
          let _ = todo.build(&mut cx); }
        tree.set_flex(tree.children(root)[0], FlexParams::flexible(1.0));
        let mounted = todo.mounted.as_ref().unwrap();
        let counts = mounted.counts.clone();
        let progress = mounted.progress.clone();
        let labels = [mounted.completion.clone(), mounted.matches.clone(), mounted.status.clone()];
        let nodes: Vec<_> = counts.iter().map(|handle| tree.resolve_widget(handle).unwrap())
            .chain(std::iter::once(tree.resolve_widget(&progress).unwrap()))
            .chain(labels.iter().map(|handle| tree.resolve_widget(handle).unwrap())).collect();
        let identities: Vec<_> = nodes.iter().map(|&node| tree.widget_id_for_node(node).unwrap()).collect();
        let stats = tree.parent(nodes[0]).unwrap();
        let footer = tree.parent(stats).unwrap();
        let band = tree.parent(footer).unwrap();
        assert_eq!(tree.children(band).len(), 2);
        let groups = tree.children(footer);
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[2], stats);
        assert_eq!(tree.children(stats), &nodes[..4]);
        let completion_group = tree.parent(nodes[4]).unwrap();
        assert_eq!(tree.node(completion_group).unwrap().flex, FlexParams::fixed(320.0));
        assert_eq!(tree.node(nodes[4]).unwrap().flex, FlexParams::fixed(158.0));
        assert_eq!(tree.node(groups[1]).unwrap().flex, FlexParams::flexible(1.0));

        let mut text = FontManagerTextEngine::new_with_system_ui();
        let icons = halcyon::core::icons::builtin_registry();
        let mut transitions = TransitionLayer::new();
        let mut active = ActiveLayoutTransitions::new();
        let mut triggers = Vec::new();
        let mut ticker = halcyon::core::app::EngineTicker::new(std::time::Instant::now());
        let mut frame = |tree: &mut WidgetTree, width| -> SceneGraph {
            ticker.begin_frame();
            build_scene(tree, root, Constraints::tight(Size::new(width, 660.0)), &app.theme,
                &mut text, &icons, 0, 0.016, &mut transitions, &mut active,
                None, 1.0, None, None, false, &mut triggers, None, None, KeyboardAuthorityMode::Navigation)
        };
        let initial = frame(&mut tree, 1080.0);
        let initial_counts = todo.model.borrow().counts();
        let mut ink = Vec::new(); captions(&initial.root, &mut ink);
        assert!(ink.contains(&format!("{}/{} completed · {:.0}%", initial_counts.completed,
            initial_counts.total, initial_counts.progress() * 100.0)));
        let geometry: Vec<_> = nodes.iter().map(|&node| tree.get_absolute_paint_rect(node).unwrap()).collect();
        todo.update(&mut tree);
        for &node in &nodes {
            assert!(!tree.node(node).unwrap().dirty_layout && !tree.node(node).unwrap().dirty_paint,
                "unchanged footer projection must report no effect");
        }
        let mut screens = ScreenStack::new(); let mut modals = ModalStack::new();
        {
            let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
            assert!(matches!(todo.settle_task_command(&mut cx, TaskCommand::SetCompleted(true),
                TaskTargets::Context(Rc::from([TaskId(1)]))), ActionOutcome::Handled));
            todo.settle(&mut cx, Intent::Status(StatusFilter::Completed));
        }
        todo.update(&mut tree);
        assert!(tree.node(nodes[4]).unwrap().dirty_paint);
        assert!(!tree.node(nodes[4]).unwrap().dirty_layout, "progress has only a paint effect");
        for (index, handle) in counts.iter().enumerate() {
            let current = todo.model.borrow().counts();
            let expected = [current.total, current.today, current.overdue, current.completed][index].to_string();
            assert_eq!(tree.read_widget(handle, |readout| readout.value().to_owned()).unwrap(), expected);
        }
        assert_eq!(tree.read_widget(&progress, ProgressBar::value).unwrap(), todo.model.borrow().counts().progress());
        assert!(tree.node(nodes[3]).unwrap().dirty_layout, "changed readout is measured");
        assert!(tree.node(nodes[5]).unwrap().dirty_layout, "changed caption is measured");
        assert!(!tree.node(nodes[0]).unwrap().dirty_layout, "unchanged total does no work");
        // Recreate only the local observation closure after the App borrow; the
        // application tree and all eight actual concrete mounts stay unchanged.
        let mut frame = |tree: &mut WidgetTree, width| -> SceneGraph {
            ticker.begin_frame();
            build_scene(tree, root, Constraints::tight(Size::new(width, 660.0)), &app.theme,
                &mut text, &icons, 1000, 0.016, &mut transitions, &mut active,
                None, 1.0, None, None, false, &mut triggers, None, None, KeyboardAuthorityMode::Navigation)
        };
        for width in [1080.0, 720.0, 1080.0] {
            let scene = frame(&mut tree, width);
            let mut ink = Vec::new(); captions(&scene.root, &mut ink);
            let count = todo.model.borrow().matching_count();
            assert!(ink.contains(&format!("{count} matching tasks")));
            assert_eq!(nodes.iter().map(|&node| tree.widget_id_for_node(node).unwrap()).collect::<Vec<_>>(), identities);
            assert_eq!(counts, todo.mounted.as_ref().unwrap().counts);
            assert_eq!(labels[0], todo.mounted.as_ref().unwrap().completion);
            let band_rect = tree.get_absolute_paint_rect(footer).unwrap();
            let last = tree.get_absolute_paint_rect(nodes[3]).unwrap();
            assert!((last.right() - (band_rect.right() - app.theme.padding.m)).abs() < 0.01);
            assert!(last.bottom() <= band_rect.bottom());
            assert_eq!(tree.get_absolute_paint_rect(nodes[4]).unwrap().width, geometry[4].width);
        }
        todo.update(&mut tree);
        assert!(nodes.iter().all(|&node| !tree.node(node).unwrap().dirty_layout && !tree.node(node).unwrap().dirty_paint));
    }

    #[test]
    fn theme_menu_trails_one_toolbar_and_preserves_mounted_drafts_across_wrap() {
        use halcyon::core::app::{EngineTicker, layout_tree};
        use halcyon::core::layout::Constraints;
        use halcyon::core::math::Size;
        use halcyon::core::rect_authority::LayoutAuthorityGuard;
        use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
        let mut todo = TodoScreen::new();
        let mut app = AppContext::new(todo_theme(false));
        let (mut screens, mut modals) = (ScreenStack::new(), ModalStack::new());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        { let mut cx = ScreenFrameContext { app: &mut app, tree: &mut tree, parent_node: root };
          let _ = todo.build(&mut cx); }
        tree.set_flex(tree.children(root)[0], FlexParams::flexible(1.0));
        let task = TaskId(1);
        { let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
          todo.settle(&mut cx, Intent::Inspect(task)); }
        todo.model.borrow_mut().edit(task, Edit::Title("Retained draft".into()));
        { let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, Some(&mut tree));
          todo.flush_pending_actions(&mut cx); }
        todo.update(&mut tree);
        let draft = todo.model.borrow().draft(task).unwrap().clone();
        let mount = todo.mounted.as_ref().unwrap();
        let nodes = [tree.resolve_widget(mount.tasks.handle()).unwrap(),
            mount.tasks.body_node(&tree).unwrap(), mount.theme, mount.inspector.as_ref().unwrap().root];
        let identities = nodes.map(|node| tree.widget_id_for_node(node).unwrap());
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let start = std::time::Instant::now();
        let mut ticker = EngineTicker::new(start);
        for (frame, (choice, width)) in [(ThemeChoice::Light, 1080.0), (ThemeChoice::Dark, 1080.0),
            (ThemeChoice::System, 900.0), (ThemeChoice::Light, 1080.0)].into_iter().enumerate()
        {
            { let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
              todo.settle(&mut cx, Intent::Theme(choice)); }
            todo.project_menus(&mut tree, Some(&mut app));
            assert!(choice == ThemeChoice::selected(&app));
            if app.take_theme_changed() { tree.mark_subtree_dirty(root); }
            ticker.begin_frame_at(start + std::time::Duration::from_millis(frame as u64 * 16));
            { let _layout = LayoutAuthorityGuard::enter();
              layout_tree(&mut tree, root, Constraints::tight(Size::new(width, 660.0)), &app.theme, &mut text, None); }
            let mount = todo.mounted.as_ref().unwrap();
            let commands = tree.parent(mount.sort).unwrap();
            let tip = tree.parent(mount.theme).unwrap();
            assert_eq!(tree.parent(tip), Some(commands));
            let mut ancestor = tree.parent(commands);
            let toolbar = loop {
                let node = ancestor.unwrap();
                if tree.node(node).unwrap().widget().as_any().is::<halcyon::widgets::Toolbar>() { break node; }
                ancestor = tree.parent(node);
            };
            let band = tree.get_absolute_paint_rect(toolbar).unwrap();
            let group = tree.get_absolute_paint_rect(commands).unwrap();
            assert_eq!(band.x, 0.0);
            assert_eq!(band.width, width);
            if width == 1080.0 {
                assert_eq!(tree.get_absolute_paint_rect(mount.search).unwrap().center().y,
                    tree.get_absolute_paint_rect(mount.theme).unwrap().center().y);
            } else { assert!(group.bottom() <= band.bottom()); }
            assert!((group.right() - (band.right() - app.theme.padding.m)).abs() < 0.01,
                "the whole command group trails its actual toolbar line");
            assert_eq!(nodes.map(|node| tree.widget_id_for_node(node).unwrap()), identities);
            assert_eq!(todo.model.borrow().draft(task), Some(&draft));
        }
    }

    fn accept_delete_confirmation(cx: &mut ScreenContext<'_>) {
        let mut queued = cx.app.take_nav_queue();
        assert_eq!(queued.len(), 1);
        let NavCommand::OpenModal(mut dialog) = queued.remove(0) else {
            panic!("expected the task delete confirmation");
        };
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        {
            let mut frame = ScreenFrameContext {
                app: cx.app,
                tree: &mut tree,
                parent_node: root,
            };
            let _ = dialog.build(&mut frame);
        }
        let children = tree.children(root);
        let [body] = children.as_slice() else {
            panic!("expected the mounted dialog body");
        };
        let owner = tree.widget_id_for_node(*body).unwrap();
        let tree_ptr = &mut tree as *mut WidgetTree;
        let mut event_cx = EventContext::new(
            owner, tree_ptr, 0, std::ptr::null_mut(), None, None, false, false,
            KeyboardAuthorityMode::Navigation,
        );
        for key_code in [KeyCode::Right, KeyCode::Enter] {
            let event = Event::Key(KeyEvent {
                key_code,
                physical_key: PhysicalKeyCode::Unknown,
                is_down: true,
                is_repeat: false,
                modifiers: Modifiers::default(),
                text: None,
            });
            assert!(tree.node_mut(*body).unwrap().widget_mut()
                .handle_event(&mut event_cx, &event, EventPhase::Target));
        }
        dialog.flush_pending_actions(cx);
        assert!(matches!(cx.app.take_nav_queue().as_slice(), [NavCommand::CloseModal]));
    }

    #[test]
    fn task_context_keeps_filtered_members_and_refuses_a_missing_member() {
        let mut todo = TodoScreen::new();
        let (hidden, anchor) = (TaskId(1), TaskId(9));
        {
            let mut model = todo.model.borrow_mut();
            let title = model.task(anchor).unwrap().title.clone();
            model.filter(|filters| filters.query = title);
            assert!(model.contains_visible(anchor));
            assert!(!model.contains_visible(hidden));
            assert!(!model.task(hidden).unwrap().completed);
        }
        let ids = [hidden, anchor];
        let targets = TaskTargets::Context(Rc::from(ids));
        let mut app = AppContext::new(todo_theme(false));
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);

        let subject = {
            let planner = todo.model.borrow();
            TaskActionSubject::captured(&ids.map(|id| planner.task(id).unwrap()))
        };
        assert!(subject.admitted(&todo.model.borrow(), None));
        todo.settle_task_command(&mut cx, TaskCommand::SetCompleted(true), targets.clone());
        assert!(todo.model.borrow().task(hidden).unwrap().completed);
        assert!(!subject.admitted(&todo.model.borrow(), None));

        todo.settle_task_command(&mut cx, TaskCommand::Delete, targets.clone());
        assert!(matches!(cx.app.take_nav_queue().as_slice(), [NavCommand::OpenModal(_)]));
        assert_eq!(todo.delete.as_ref().unwrap().targets.ids(), &ids);

        assert!(todo.model.borrow_mut().delete(hidden));
        let count = todo.model.borrow().counts().total;
        todo.settle_task_command(&mut cx, TaskCommand::Duplicate, targets);
        assert_eq!(todo.model.borrow().counts().total, count);
        assert!(todo.model.borrow().task(anchor).is_some());
        assert!(cx.app.take_nav_queue().is_empty());
    }

    #[test]
    fn confirmed_context_delete_revalidates_the_entire_filtered_target_set() {
        for remove_member in [false, true] {
            let mut todo = TodoScreen::new();
            let ids = [TaskId(1), TaskId(9)];
            {
                let mut model = todo.model.borrow_mut();
                let title = model.task(ids[1]).unwrap().title.clone();
                model.filter(|filters| filters.query = title);
                assert!(!model.contains_visible(ids[0]));
                assert!(model.contains_visible(ids[1]));
            }
            let mut app = AppContext::new(todo_theme(false));
            let mut screens = ScreenStack::new();
            let mut modals = ModalStack::new();
            let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
            let targets = TaskTargets::Context(Rc::from(ids));
            todo.settle_task_command(&mut cx, TaskCommand::Delete, targets);
            assert_eq!(todo.delete.as_ref().unwrap().targets.ids(), &ids);
            if remove_member {
                assert!(todo.model.borrow_mut().delete(ids[0]));
            }
            let before = todo.model.borrow().counts().total;
            accept_delete_confirmation(&mut cx);
            assert_eq!(todo.delete.as_ref().unwrap().dialog.pressed_key().as_deref(), Some("delete"));
            todo.settle_delete(&mut cx);
            assert!(todo.delete.is_none());
            let model = todo.model.borrow();
            assert!(model.task(ids[0]).is_none());
            assert_eq!(model.task(ids[1]).is_some(), remove_member);
            assert_eq!(model.counts().total, if remove_member { before } else { before - 2 });
            assert_eq!(todo.status.is_empty(), remove_member);
        }
    }

    #[test]
    fn inspected_task_drafts_and_command_scopes_survive_focus_and_retirement() {
        let mut todo = TodoScreen::new();
        let mut app = AppContext::new(todo_theme(false));
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        {
            let mut frame = ScreenFrameContext { app: &mut app, tree: &mut tree, parent_node: root };
            let _ = todo.build(&mut frame);
        }
        let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        let (inspected, focused) = (TaskId(1), TaskId(9));
        todo.settle(&mut cx, Intent::Select(inspected));
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());
        todo.settle(&mut cx, Intent::Inspect(inspected));
        flush(&mut todo, &mut cx, &mut tree);
        let form = todo.mounted.as_ref().unwrap().inspector.as_ref().unwrap().root;
        {
            let mut model = todo.model.borrow_mut();
            assert!(model.edit(inspected, Edit::Estimate(17)));
            assert!(model.edit(focused, Edit::Completed(false)));
            assert!(model.edit(focused, Edit::Estimate(23)));
        }
        todo.settle(&mut cx, Intent::Select(focused));
        flush(&mut todo, &mut cx, &mut tree);
        assert_eq!(todo.inspected, Some(inspected));
        assert_eq!(todo.mounted.as_ref().unwrap().inspector.as_ref().unwrap().root, form);
        let focused_draft = todo.model.borrow().draft(focused).unwrap().clone();
        todo.settle(&mut cx, Intent::Cancel(inspected));
        assert!(!todo.model.borrow().has_draft(inspected));
        assert_eq!(todo.model.borrow().draft(focused), Some(&focused_draft));
        assert!(todo.model.borrow_mut().edit(inspected, Edit::Estimate(19)));
        todo.settle(&mut cx, Intent::Apply(inspected));
        assert_eq!(todo.model.borrow().task(inspected).unwrap().estimate, 19);
        assert_eq!(todo.model.borrow().draft(focused), Some(&focused_draft));
        let before = todo.model.borrow().counts().total;
        todo.settle_task_command(&mut cx, TaskCommand::Duplicate, TaskTargets::Focused(focused));
        assert_eq!(todo.model.borrow().counts().total, before + 1);
        assert_eq!(todo.inspected, Some(inspected));
        let targets = TaskTargets::Context(Rc::from([inspected, focused]));
        todo.settle_task_command(&mut cx, TaskCommand::SetCompleted(true), targets);
        assert!([inspected, focused].into_iter().all(|id| todo.model.borrow().task(id).unwrap().completed));
        assert!(todo.model.borrow_mut().edit(inspected, Edit::Completed(false)));
        let draft = todo.model.borrow().draft(inspected).unwrap().clone();
        let title = todo.model.borrow().task(focused).unwrap().title.clone();
        let search = todo.mounted.as_ref().unwrap().search_value.writer();
        search.set(title);
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.inspected.is_none());
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());
        assert_eq!(todo.model.borrow().draft(inspected), Some(&draft));
        search.set(String::new());
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());
        todo.settle(&mut cx, Intent::Inspect(inspected));
        flush(&mut todo, &mut cx, &mut tree);
        todo.settle(&mut cx, Intent::ClearCurrent);
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.inspected.is_none());
        assert_eq!(todo.model.borrow().draft(inspected), Some(&draft));
        todo.settle(&mut cx, Intent::Select(inspected));
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());
        todo.settle(&mut cx, Intent::Inspect(inspected));
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.model.borrow_mut().delete(inspected));
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.inspected.is_none());
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());
    }
}

enum Intent {
    Status(StatusFilter),
    Date(DateFilter),
    Select(TaskId),
    Inspect(TaskId),
    ClearCurrent,
    Theme(ThemeChoice),
    NewTask,
    Created(bool),
    RowCompleted(bool),
    Apply(TaskId),
    Cancel(TaskId),
    RowContext(TaskId, Point, Vec<TaskId>),
}

struct FooterMounts {
    progress: WidgetHandle<ProgressBar>,
    completion: WidgetHandle<Label>,
    matches: WidgetHandle<Label>,
    status: WidgetHandle<Label>,
    counts: [WidgetHandle<LabelValueReadout>; 4],
}

struct Mounted {
    actions: NodeId,
    #[cfg(test)]
    search: NodeId,
    search_binder: FormBinder,
    search_value: ValueSlot<String>,
    counts: [WidgetHandle<LabelValueReadout>; 4],
    sort: NodeId,
    theme: NodeId,
    projects: NodeId,
    project_focus: Option<u64>,
    task_region: NodeId,
    task_pane: NodeId,
    task_split_ratio: Rc<Cell<f32>>,
    tasks: ListViewMount<TaskSource>,
    order_input: u64,
    order_revision: Option<OrderRevision>,
    inspector: Option<TaskForm>,
    new_inspector_commands: Option<[NodeId; 2]>,
    selection_available: bool,
    progress: WidgetHandle<ProgressBar>,
    completion: WidgetHandle<Label>,
    matches: WidgetHandle<Label>,
    status: WidgetHandle<Label>,
}

impl Mounted {
    fn confirmed_sort(&self, tree: &mut WidgetTree) -> (SortField, SortDirection) {
        tree.read_widget(self.tasks.handle(), |list| list.applied_sort().and_then(|snapshot| {
                let term = snapshot.spec.terms.first()?;
                Some((sort_field(&term.key)?, term.direction))
            }))
            .expect("current TODO task ListView")
            .unwrap_or((SortField::Due, SortDirection::Ascending))
    }

    fn request_sort(&self, tree: &mut WidgetTree, field: SortField, direction: SortDirection) {
        let _ = tree.update_widget(self.tasks.handle(), |list, _| list.request_sort(
            SortOperation::SetDirection {
                key: sort_key(field),
                direction,
                additive: false,
            },
        )).expect("current TODO task ListView sort request");
    }

    fn project_inspector(
        &mut self,
        tree: &mut WidgetTree,
        model: &Rc<RefCell<Planner>>,
        current: Option<TaskId>,
    ) {
        let Some(id) = current else {
            self.new_inspector_commands = None;
            if let Some(inspector) = self.inspector.take() {
                tree.replace_widget_only(self.task_region, Box::new(Flex::column()));
                tree.remove_node(inspector.root);
            }
            return;
        };

        // Change the layout owner around the task list. The list and its
        // scrolling and selection owners keep their original nodes.
        let inspector = self.inspector.get_or_insert_with(|| {
            let inspector = TaskForm::mount(tree, self.task_region, model, id);
            let ratio = Rc::clone(&self.task_split_ratio);
            let split = SplitPane::horizontal(self.task_pane, inspector.root)
                .with_compact_gutter(true)
                .initial_ratio(ratio.get())
                .leading_min(410.0)
                .trailing_min(300.0)
                .with_interaction_policy(VISIBLE_DIVIDER)
                .on_ratio_changed(move |value| ratio.set(value));
            tree.replace_widget_only(self.task_region, Box::new(split));
            inspector
        });
        if inspector.project(tree, model, id) {
            self.new_inspector_commands = None;
        }
        let has_draft = model.borrow().has_draft(id);
        if !has_draft {
            self.new_inspector_commands = None;
        }
        if let Some(nodes) = inspector.project_actions(tree, has_draft, || {
            [Button::with_text("Apply"), Button::with_text("Cancel")]
        }) {
            self.new_inspector_commands = Some(nodes);
        }
    }

    fn project(
        &mut self,
        tree: &mut WidgetTree,
        model: &Rc<RefCell<Planner>>,
        status: &str,
    ) -> bool {
        let mut project_changed = false;
        let project_key = mounted_mut::<TreeView>(tree, self.projects)
            .selection_state()
            .focus_key;
        if self.project_focus != project_key {
            self.project_focus = project_key;
            if let Some(scope) = project_key.and_then(scope_for_node) {
                let mut planner = model.borrow_mut();
                project_changed = planner.filters().project != scope;
                planner.filter(|filters| filters.project = scope);
            }
        }

        // Settle provider deaths before observing this projection's real selection/focus.
        let version = model.borrow().order_input_revision();
        if self.order_input != version {
            tree.update_widget(self.tasks.handle(), |list, _| list.refresh_visible_cells())
                .expect("current TODO task ListView refresh");
            let body = self.tasks.body_node(tree).expect("current TODO task body");
            tree.mark_paint_dirty(body);
            self.order_input = version;
        }

        let focused_row = tree.read_widget(self.tasks.handle(), ListView::focused_row)
            .expect("current TODO task ListView focus");
        let selected = tree.read_widget(self.tasks.handle(), ListView::selection_count)
            .expect("current TODO task selection");
        let mut planner = model.borrow_mut();
        if planner.current().is_none()
            && let Some(row) = focused_row
        {
            // A filter can clear current while the list keeps its focus. Select only admits visible tasks.
            planner.select(TaskId(row.raw()));
        }
        let selection_available = planner.current().is_some();
        let counts = planner.counts();
        let matching = planner.matching_count();
        drop(planner);

        if self.selection_available != selection_available {
            self.selection_available = selection_available;
            tree.request_widget_enabled(self.actions, selection_available)
                .expect("mounted DropdownMenu supports ordinary availability");
        }

        let revision = tree.read_widget(self.tasks.handle(), |list| list.applied_sort()
            .map(|snapshot| snapshot.order_revision)).expect("current TODO task sort snapshot");
        if self.order_revision != revision {
            self.order_revision = revision;
            let body = self.tasks.body_node(tree).expect("current TODO task body");
            tree.mark_layout_dirty(body);
        }

        for (handle, value) in self.counts.iter().zip([
            counts.total,
            counts.today,
            counts.overdue,
            counts.completed,
        ]) {
            let value = value.to_string();
            tree.update_widget(handle, |readout, effects| {
                if readout.value() != value {
                    readout.set_value(value);
                    effects.invalidate_layout();
                }
            }).expect("current TODO footer readout mount");
        }
        let fraction = counts.progress();
        tree.update_widget(&self.progress, |progress, effects| {
            if progress.value() != fraction {
                progress.set_value(fraction);
                effects.invalidate_paint();
            }
        }).expect("current TODO footer progress mount");
        let mut selection = if selected == 1 {
            "1 task selected".into()
        } else {
            format!("{selected} tasks selected")
        };
        if !status.is_empty() {
            selection.push_str(" · ");
            selection.push_str(status);
        } else if matching == 0 {
            selection.push_str(" · No tasks match");
        }
        for (handle, text) in [
            (&self.completion, format!("{}/{} completed · {:.0}%",
                counts.completed, counts.total, fraction * 100.0)),
            (&self.matches, if matching == 1 { "1 matching task".into() }
                else { format!("{matching} matching tasks") }),
            (&self.status, selection),
        ] {
            tree.update_widget(handle, |label, effects| {
                if label.text != text {
                    label.set_text(text);
                    effects.invalidate_layout();
                }
            }).expect("current TODO footer caption mount");
        }
        project_changed
    }
}

struct PendingDelete {
    targets: TaskTargets,
    dialog: DialogHandle,
    continuation: Option<ActionContinuation>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CommandFacts {
    current: Option<TaskId>,
    inspected: Option<TaskId>,
    order_revision: u64,
    editor_revision: u64,
    delete_pending: bool,
}

pub struct TodoScreen {
    placeholder: Label,
    model: Rc<RefCell<Planner>>,
    inspected: Option<TaskId>,
    intents: Rc<RefCell<Vec<Intent>>>,
    mounted: Option<Mounted>,
    status: String,
    actions_menu: PlannerMenu,
    sort_menu: PlannerMenu,
    theme_menu: PlannerMenu,
    task_context: Option<TaskContextMenu>,
    delete: Option<PendingDelete>,
    rebuild: bool,
    action_provider: Option<ActionProviderId>,
    published_commands: Option<CommandFacts>,
}

impl TodoScreen {
    pub fn new() -> Self {
        Self {
            placeholder: Label::new(""),
            model: Rc::new(RefCell::new(Planner::new(Local::now().date_naive()))),
            inspected: None,
            intents: Rc::new(RefCell::new(Vec::new())),
            mounted: None,
            status: String::new(),
            actions_menu: PlannerMenu::new(),
            sort_menu: PlannerMenu::new(),
            theme_menu: PlannerMenu::new(),
            task_context: None,
            delete: None,
            rebuild: true,
            action_provider: None,
            published_commands: None,
        }
    }

    fn notify(&mut self, cx: &mut ScreenContext<'_>, message: impl Into<String>) {
        self.status = message.into();
        cx.push_toast(self.status.clone(), 4200, None);
    }

    fn drain_values(&mut self, cx: &ScreenContext<'_>) {
        let Some(mount) = &mut self.mounted else { return };
        let mut query = None;
        mount.search_binder.bind(cx, |values| {
            query = values.take(&mount.search_value).expect("mounted search slot");
        });
        let edits = mount.inspector.as_mut().map(|form| form.drain(cx));
        // No form boundary or widget borrow overlaps application mutation.
        let mut model = self.model.borrow_mut();
        if let Some(edits) = edits { edits.apply(&mut model); }
        if let Some(query) = query && model.filters().query != query {
            model.filter(|filters| filters.query = query);
            self.status.clear();
        }
    }

    fn settle_menu(&mut self, cx: &mut ScreenContext<'_>) {
        // Sorting remains a view configuration transaction.
        if let Some(command) = self.sort_menu.result() {
            self.settle_command(cx, command);
        }
        if let Some(command) = self.theme_menu.result() {
            self.settle_command(cx, command);
        }
    }

    fn settle_command(&mut self, cx: &mut ScreenContext<'_>, command: MenuCommand) {
        match command {
            MenuCommand::Tasks(command, targets) => { self.settle_task_command(cx, command, targets); }
            MenuCommand::Sort(field, direction) => {
                if let (Some(mount), Some(tree)) = (&self.mounted, cx.tree.as_deref_mut()) {
                    mount.request_sort(tree, field, direction);
                }
            }
            MenuCommand::Theme(choice) => self.settle(cx, Intent::Theme(choice)),
        }
    }

    fn settle_task_command(&mut self, cx: &mut ScreenContext<'_>, command: TaskCommand, targets: TaskTargets) -> ActionOutcome {
        let mut model = self.model.borrow_mut();
        if targets.ids().is_empty() || !targets.admitted(&model) {
            return ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        let ids = targets.ids();
        let count = ids.len();
        match command {
            TaskCommand::Duplicate => {
                for &id in ids {
                    model.duplicate(id);
                }
                drop(model);
                let message = if count == 1 { "Task duplicated.".into() } else { format!("{count} tasks duplicated.") };
                self.notify(cx, message);
            }
            TaskCommand::SetCompleted(value) => {
                for &id in ids {
                    model.complete(id, value);
                }
                drop(model);
                let message = match (count, value) {
                    (1, true) => "Task marked completed.".into(),
                    (1, false) => "Task reopened.".into(),
                    (_, true) => format!("{count} tasks marked completed."),
                    (_, false) => format!("{count} tasks reopened."),
                };
                self.notify(cx, message);
            }
            TaskCommand::Delete => {
                if self.delete.is_some() {
                    return ActionOutcome::Rejected(ActionRefusal::Disabled(None));
                }
                let label = if let [id] = ids {
                    format!("“{}”", model.task(*id).expect("admitted menu target").title)
                } else {
                    format!("{count} selected tasks")
                };
                drop(model);
                let dialog = confirm_delete(cx, label, count > 1);
                let continuation = cx.defer_current_action();
                self.delete = Some(PendingDelete { targets, dialog, continuation });
                if let Some(token) = continuation {
                    return ActionOutcome::Deferred(token);
                }
            }
        }
        ActionOutcome::Handled
    }

    fn open_task_context(&mut self, cx: &mut ScreenContext<'_>, id: TaskId, point: Point, targets: Vec<TaskId>) {
        if self.task_context.is_some() || !cx.modals.is_empty() || !targets.contains(&id) {
            return;
        }
        let model = self.model.borrow();
        let tasks: Option<Vec<_>> = targets.iter().map(|&id| model.task(id)).collect();
        if let Some(tasks) = tasks {
            self.task_context = TaskContextMenu::open(cx, id, point, &tasks);
        }
    }

    fn project_context_row(&self, tree: &mut WidgetTree) {
        let Some(mount) = &self.mounted else { return };
        let context_row = self.task_context.as_ref().and_then(TaskContextMenu::open_target)
            .map(|task| RowId::from_raw(task.0));
        if tree.update_widget(mount.tasks.handle(), |list, _| list.set_context_row(context_row))
            .expect("current TODO task contextual row") {
            let body = mount.tasks.body_node(tree).expect("current TODO task body");
            tree.mark_paint_dirty(body);
        }
    }

    fn retire_stale_context(&mut self, cx: &mut ScreenContext<'_>) {
        if self.task_context.as_ref().is_some_and(|menu| !menu.is_current(&self.model.borrow())) {
            let menu = self.task_context.take().unwrap();
            // A consumed selection already asked the existing modal to close.
            if menu.is_open() {
                menu.dismiss();
                cx.nav_close_modal();
            }
        }
    }

    fn settle_task_context(&mut self, cx: &mut ScreenContext<'_>) {
        self.retire_stale_context(cx);
        let Some(menu) = &self.task_context else { return };
        if !menu.is_open() {
            self.task_context = None;
        }
    }

    fn settle_delete(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(pending) = &self.delete else {
            return;
        };
        if pending.dialog.is_open() {
            return;
        }
        let pending = self.delete.take().unwrap();
        let accepted = pending.dialog.pressed_key().as_deref() == Some("delete");
        if let Some(token) = pending.continuation {
            cx.settle_action_confirmation(token, accepted);
            return;
        }
        if accepted {
            self.delete_tasks(cx, pending.targets);
        }
    }

    fn delete_tasks(&mut self, cx: &mut ScreenContext<'_>, targets: TaskTargets) -> ActionOutcome {
        let mut model = self.model.borrow_mut();
        if targets.ids().is_empty() || !targets.admitted(&model) {
            return ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        let ids = targets.ids();
        for &id in ids {
            model.delete(id);
        }
        drop(model);
        let message = if ids.len() == 1 { "Task deleted.".into() } else { format!("{} tasks deleted.", ids.len()) };
        self.notify(cx, message);
        ActionOutcome::Handled
    }

    fn settle(&mut self, cx: &mut ScreenContext<'_>, intent: Intent) {
        self.drain_values(cx);
        match intent {
            Intent::Status(status) => {
                self.status.clear();
                let mut model = self.model.borrow_mut();
                if model.filters().status != status {
                    model.filter(|filters| filters.status = status);
                }
            }
            Intent::Date(date) => {
                self.status.clear();
                let mut model = self.model.borrow_mut();
                if model.filters().date != date {
                    model.filter(|filters| filters.date = date);
                }
            }
            Intent::Select(id) => {
                let mut planner = self.model.borrow_mut();
                let previous = planner.current();
                planner.select(id);
                if planner.current() != previous {
                    self.status.clear();
                }
            }
            Intent::ClearCurrent => {
                self.inspected = None;
                if self.model.borrow_mut().clear_current() {
                    self.status.clear();
                }
            }
            Intent::Inspect(id) => {
                if self.model.borrow().contains_visible(id) {
                    self.inspected = Some(id);
                }
            }
            Intent::Theme(choice) => match choice {
                ThemeChoice::Light => cx.app.set_theme(todo_theme(false)),
                ThemeChoice::Dark => cx.app.set_theme(todo_theme(true)),
                ThemeChoice::System => cx.app.follow_system_theme(todo_theme(false), todo_theme(true)),
            },
            Intent::NewTask => {
                let intents = Rc::clone(&self.intents);
                cx.nav_open_modal(Box::new(NewTask::new(
                    Rc::clone(&self.model),
                    move |visible| {
                        intents.borrow_mut().push(Intent::Created(visible));
                    },
                )));
            }
            Intent::Created(visible) => {
                self.notify(cx, if visible { "Task created." } else { "Task created. Current filters hide it." });
            }
            Intent::RowCompleted(value) => {
                self.status = if value {
                    "Task marked completed."
                } else {
                    "Task reopened."
                }
                .into();
            }
            Intent::Apply(id) => {
                let result = self.model.borrow_mut().apply(id);
                match result {
                    Ok(true) => {
                        let message = if self.model.borrow().contains_visible(id) {
                            "Changes applied in memory."
                        } else {
                            "Changes applied. Current filters hide the task."
                        };
                        self.notify(cx, message);
                    }
                    Ok(false) => {}
                    Err(error) => self.notify(cx, error),
                }
            }
            Intent::Cancel(id) => {
                if self.model.borrow_mut().cancel(id) {
                    self.status = "Unapplied edits discarded.".into();
                }
            }
            Intent::RowContext(id, point, targets) => self.open_task_context(cx, id, point, targets),
        }
    }

    fn project_menus(&mut self, tree: &mut WidgetTree, mut app: Option<&mut halcyon::core::app::AppContext>) {
        let Some(mount) = &self.mounted else {
            return;
        };
        let multiple = tree.read_widget(mount.tasks.handle(), |list| list.selection_count() > 1)
            .expect("current TODO task menu selection");
        let items = (self.action_provider.is_some() && app.is_some()).then(|| {
            let planner = self.model.borrow();
            self.actions_menu
                .prepare_task(planner.current().and_then(|id| planner.task(id)), multiple)
        }).flatten();
        if let Some(items) = items {
            let bindings = self.actions_menu.action_bindings(self.action_provider.as_ref().unwrap());
            app.as_deref_mut().unwrap().set_action_dropdown_bindings(tree, mount.actions, items, bindings)
                .expect("unique task command leaves");
        }
        let (field, direction) = mount.confirmed_sort(tree);
        if let Some(items) = self.sort_menu.prepare_sort(field, direction) {
            mounted_mut::<DropdownMenu>(tree, mount.sort).set_actions(items);
            tree.mark_paint_dirty(mount.sort);
        }
        if let Some(app) = app
            && let Some(items) = self.theme_menu.prepare_theme(ThemeChoice::selected(app))
        {
            mounted_mut::<DropdownMenu>(tree, mount.theme).set_actions(items);
            tree.mark_paint_dirty(mount.theme);
        }
    }

    fn publish_command_facts(&mut self, cx: &mut ScreenContext<'_>) {
        let facts = {
            let planner = self.model.borrow();
            CommandFacts { current: planner.current(), inspected: self.inspected,
                order_revision: planner.order_input_revision(), editor_revision: planner.editor_revision(),
                delete_pending: self.delete.is_some() }
        };
        if self.published_commands.replace(facts) != Some(facts) {
            cx.invalidate_actions();
        }
    }

    fn project_settled_inspector(&mut self, cx: &mut ScreenContext<'_>) {
        if self.inspected.is_some_and(|id| !self.model.borrow().contains_visible(id)) {
            self.inspected = None;
        }
        if let (Some(mount), Some(tree)) = (&mut self.mounted, cx.tree.as_deref_mut()) {
            mount.project_inspector(tree, &self.model, self.inspected);
        }
    }

}

fn segments(
    labels: &[&str],
    selected: usize,
    intents: &Rc<RefCell<Vec<Intent>>>,
    next: impl Fn(usize) -> Intent + 'static,
) -> SegmentedControl {
    let intents = Rc::clone(intents);
    SegmentedControl::new(labels.iter().copied().map(Segment::new).collect(), selected)
        .with_equal_width(false)
        .on_change(move |index| intents.borrow_mut().push(next(index)))
}

impl Screen for TodoScreen {
    fn action_definitions(&self) -> &[ActionDefinition] { &TASK_ACTIONS }

    fn default_action_request(&self, id: ActionId) -> Option<ActionRequest> {
        if id == SET_COMPLETED.id() {
            let planner = self.model.borrow();
            let task = planner.task(planner.current()?)?;
            return Some(SET_COMPLETED.request(!task.completed));
        }
        TASK_ACTIONS.iter().find(|definition| definition.id == id)?.unit_request()
    }

    fn evaluate_action(&self, request: &ActionRequest, exact: Option<&ActionSubject>) -> ActionClaim {
        if NEW_TASK.arguments(request).is_some() {
            return if exact.is_none_or(|subject| *subject == ActionSubject::unit()) {
                ActionClaim::present(ActionSubject::unit(), ActionFacts::enabled())
            } else {
                ActionClaim::Rejected(ActionRefusal::InvalidRequest)
            };
        }
        let inspector = APPLY.arguments(request).is_some() || CANCEL.arguments(request).is_some();
        let command = TaskCommand::from_request(request);
        if !inspector && command.is_none() {
            return ActionClaim::Absent;
        }
        let planner = self.model.borrow();
        let subject = if let Some(subject) = exact {
            let Some(target) = subject.value::<TaskActionSubject>() else {
                return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
            };
            if inspector != matches!(target, TaskActionSubject::Inspected(_)) {
                return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
            }
            subject.clone()
        } else {
            let selected = if inspector {
                self.inspected.map(TaskActionSubject::Inspected)
            } else {
                planner.current().map(TaskActionSubject::Focused)
            };
            let Some(target) = selected else {
                return ActionClaim::present(ActionSubject::unit(), ActionFacts::disabled(None));
            };
            ActionSubject::new(target)
        };
        let target = subject.value::<TaskActionSubject>().unwrap();
        if !target.admitted(&planner, self.inspected) {
            return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        let mut facts = if matches!(target, TaskActionSubject::Inspected(id) if !planner.has_draft(*id))
            || matches!(command, Some(TaskCommand::Delete)) && self.delete.is_some()
        {
            ActionFacts::disabled(None)
        } else {
            ActionFacts::enabled()
        };
        if matches!(command, Some(TaskCommand::SetCompleted(false))) {
            facts = facts.with_label("Reopen");
        }
        ActionClaim::present(subject, facts)
    }

    fn execute_action(
        &mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject,
    ) -> ActionOutcome {
        self.drain_values(cx);
        let outcome = if NEW_TASK.arguments(request).is_some() {
            self.settle(cx, Intent::NewTask);
            ActionOutcome::Handled
        } else if let Some(target) = subject.value::<TaskActionSubject>() {
            match target {
                TaskActionSubject::Inspected(id) => {
                    if APPLY.arguments(request).is_some() {
                        self.settle(cx, Intent::Apply(*id));
                        if self.model.borrow().has_draft(*id) {
                            ActionOutcome::Rejected(ActionRefusal::InvalidRequest)
                        } else {
                            self.project_settled_inspector(cx);
                            ActionOutcome::Handled
                        }
                    } else if CANCEL.arguments(request).is_some() {
                        self.settle(cx, Intent::Cancel(*id));
                        self.project_settled_inspector(cx);
                        ActionOutcome::Handled
                    } else { ActionOutcome::Rejected(ActionRefusal::InvalidRequest) }
                }
                _ => match (TaskCommand::from_request(request), target.targets()) {
                    (Some(command), Some(targets)) => self.settle_task_command(cx, command, targets),
                    _ => ActionOutcome::Rejected(ActionRefusal::InvalidRequest),
                },
            }
        } else { ActionOutcome::Rejected(ActionRefusal::InvalidRequest) };
        self.publish_command_facts(cx);
        outcome
    }

    fn complete_action(
        &mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject,
    ) -> ActionOutcome {
        self.drain_values(cx);
        if DELETE.arguments(request).is_none() {
            return ActionOutcome::Rejected(ActionRefusal::InvalidRequest);
        }
        let Some(targets) = subject.value::<TaskActionSubject>().and_then(TaskActionSubject::targets) else {
            return ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime);
        };
        let outcome = self.delete_tasks(cx, targets);
        self.publish_command_facts(cx);
        outcome
    }

    fn evaluate_action_confirmation(&self, request: &ActionRequest, subject: &ActionSubject) -> ActionClaim {
        if DELETE.arguments(request).is_none() {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        }
        let Some(targets) = subject.value::<TaskActionSubject>().and_then(TaskActionSubject::targets) else {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        };
        if targets.ids().is_empty() || !targets.admitted(&self.model.borrow()) {
            return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        ActionClaim::present(subject.clone(), ActionFacts::enabled())
    }

    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if let Some(menu) = self.task_context.take() {
            menu.dismiss();
        }
        let root = cx.mount_child(Box::new(Flex::column()));
        let padding = cx.app.theme.padding.m;
        let tree = &mut *cx.tree;
        let toolbar = halcyon::widgets::Toolbar::new()
            .with_overflow(halcyon::widgets::ToolbarOverflow::Wrap)
            .with_group_spacing(4.0)
            .mount(tree, root);
        tree.set_flex(toolbar.toolbar, FlexParams::new(0.0, 0.0, 0.0));
        let toolbar = toolbar.content;
        let search_binder = FormBinder::new();
        let search_value = search_binder.slot();
        let search_writer = search_value.writer();
        let mut search = TextField::new()
            .with_placeholder("Search tasks")
            .with_text(self.model.borrow().filters().query.as_str());
        search.set_on_change(move |text| search_writer.set(text.to_owned()));
        let search = tree.add_child(toolbar, Box::new(search), None, 0);
        tree.set_flex(search, FlexParams::fixed(180.0));
        let status = segments(&["All", "Open", "Completed"], 0, &self.intents, |i| {
            Intent::Status(StatusFilter::ALL[i])
        });
        tree.add_child(toolbar, Box::new(status), None, 0);
        let date = segments(
            &["Any date", "Today", "Upcoming", "Overdue"],
            0,
            &self.intents,
            |i| Intent::Date(DateFilter::ALL[i]),
        );
        tree.add_child(toolbar, Box::new(date), None, 0);
        let trailing = tree.add_child(toolbar, Box::new(Flex::row()), None, 0);
        tree.set_flex(trailing, FlexParams::flexible(1.0));
        let space = tree.add_child(trailing, Box::new(FlexSpacer::new()), None, 0);
        tree.set_flex(space, FlexParams::flexible(1.0));
        let commands = tree.add_child(
            trailing,
            Box::new(halcyon::widgets::ToolbarGroup::new().with_spacing(4.0)),
            None,
            0,
        );
        let new_task = tree.add_child(
            commands,
            Box::new(Button::with_text("New task")),
            None,
            0,
        );
        cx.app.bind_action_button(tree, new_task, ActionExposure::new(NEW_TASK.request(()), ActionTarget::contextual()))
            .expect("ordinary mounted new task Button");
        let tip = tree.add_child(
            commands,
            Box::new(TooltipHost::new("Actions for the focused task")),
            None,
            0,
        );
        let actions = tree.add_child(
            tip,
            Box::new(
                self.actions_menu
                    .trigger("Actions", self.model.borrow().current().is_none()),
            ),
            None,
            0,
        );
        cx.app.enroll_action_dropdown(tree, actions).expect("ordinary mounted task DropdownMenu");
        tree.set_flex(tip, FlexParams::fixed(80.0));
        let sort = tree.add_child(
            commands,
            Box::new(self.sort_menu.trigger("Sort", false)),
            None,
            0,
        );
        tree.set_flex(sort, FlexParams::fixed(64.0));

        let theme_tip = tree.add_child(commands, Box::new(TooltipHost::new("Theme")), None, 0);
        let theme = tree.add_child(theme_tip, Box::new(self.theme_menu.trigger("Theme", false)
            .with_icon_trigger(IconId::SUN, IconId::MOON)), None, 0);

        let split = tree.add_child(root, Box::new(Label::new("")), None, 0);
        tree.set_flex(split, FlexParams::flexible(1.0));
        let project_pane =
            tree.add_child(split, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        let projects = mount_projects(tree, project_pane);
        tree.set_flex(projects, FlexParams::flexible(1.0));

        let right = tree.add_child(split, Box::new(Flex::column()), None, 0);
        let task_pane = tree.add_child(right, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        tree.set_flex(task_pane, FlexParams::flexible(1.0));
        let focus = Rc::clone(&self.intents);
        let inspect = Rc::clone(&self.intents);
        let complete = Rc::clone(&self.intents);
        let context = Rc::clone(&self.intents);
        let tasks = mount_task_list(
            tree,
            task_pane,
            Rc::clone(&self.model),
            move |id| {
                focus.borrow_mut().push(match id {
                    Some(id) => Intent::Select(id),
                    None => Intent::ClearCurrent,
                })
            },
            move |id| inspect.borrow_mut().push(Intent::Inspect(id)),
            move |_, value| complete.borrow_mut().push(Intent::RowCompleted(value)),
            move |id, point, targets| context.borrow_mut().push(Intent::RowContext(id, point, targets)),
        );
        tree.replace_widget_only(
            split,
            Box::new(
                SplitPane::horizontal(project_pane, right)
                    .with_compact_gutter(true)
                    .initial_ratio(0.181)
                    .leading_min(188.0)
                    .trailing_min(718.0)
                    .with_interaction_policy(VISIBLE_DIVIDER),
            ),
        );

        let ((), FooterMounts { progress, completion, matches, status, counts }) = mount(
            tree, root, flex(Flex::column().with_spacing(2.0), (
                widget(Divider::horizontal()),
                flex(
                    Flex::row()
                        .with_align_items(Alignment::Center)
                        .with_wrap()
                        .with_padding(EdgeInsets::new(4.0, padding, 4.0, padding))
                        .with_justify_content(Justification::End)
                        .with_spacing(8.0),
                    build(|footer| {
                        let (progress, completion, matches, status) = footer.mount(flex(
                            Flex::row().with_spacing(12.0).with_align_items(Alignment::Center),
                            build(|leading| {
                                let (progress, completion) = leading.mount(flex(
                                    Flex::row().with_spacing(12.0).with_align_items(Alignment::Center), (
                                        widget(ProgressBar::new()).with_flex(FlexParams::fixed(158.0)).capture(),
                                        widget(Label::new("").with_size(12.0)).capture(),
                                    ),
                                ).with_flex(FlexParams::fixed(320.0)))?;
                                let matches = leading.mount(widget(Label::new("").with_size(12.0)).capture())?;
                                let status = leading.mount(widget(Label::new("").with_size(12.0)).capture())?;
                                Ok((progress, completion, matches, status))
                            }),
                        ))?;
                        footer.mount(widget(FlexSpacer::new()).with_flex(FlexParams::flexible(1.0)))?;
                        let (total, today, overdue, completed) = footer.mount(flex(
                            Flex::row().with_spacing(8.0).with_align_items(Alignment::Center), (
                            widget(LabelValueReadout::new("Total", "0").with_severity(Severity::Neutral)).capture(),
                            widget(LabelValueReadout::new("Today", "0").with_severity(Severity::Warning)).capture(),
                            widget(LabelValueReadout::new("Overdue", "0").with_severity(Severity::Error)).capture(),
                            widget(LabelValueReadout::new("Completed", "0").with_severity(Severity::Success)).capture(),
                            ),
                        ))?;
                        Ok(FooterMounts { progress, completion, matches, status,
                            counts: [total, today, overdue, completed] })
                    }),
                ),
            )),
        ).expect("TODO footer composition");

        let mut mounted = Mounted {
            actions,
            #[cfg(test)]
            search,
            search_binder,
            search_value,
            counts,
            sort,
            theme,
            projects,
            project_focus: None,
            task_region: right,
            task_pane,
            task_split_ratio: Rc::new(Cell::new(0.634)),
            tasks,
            order_input: 0,
            order_revision: None,
            inspector: None,
            new_inspector_commands: None,
            selection_available: self.model.borrow().current().is_some(),
            progress,
            completion,
            matches,
            status,
        };
        mounted.project(tree, &self.model, &self.status);
        mounted.project_inspector(tree, &self.model, self.inspected);
        self.mounted = Some(mounted);
        self.project_menus(tree, Some(cx.app));
        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        self.actions_menu.dismiss();
        self.sort_menu.dismiss();
        self.theme_menu.dismiss();
        self.action_provider = None;
        self.published_commands = None;
        if let Some(menu) = self.task_context.take() {
            menu.dismiss();
        }
        if let Some(tree) = cx.tree.as_deref_mut() {
            self.project_context_row(tree);
        }
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.action_provider = cx.action_provider();
        self.drain_values(cx);
        self.model.borrow_mut().set_today(Local::now().date_naive());
        self.settle_delete(cx);
        self.settle_menu(cx);
        let pending = std::mem::take(&mut *self.intents.borrow_mut());
        for intent in pending {
            self.settle(cx, intent);
        }
        self.settle_task_context(cx);
        if let (Some(mount), Some(tree)) = (&mut self.mounted, cx.tree.as_deref_mut()) {
            mount.project(tree, &self.model, &self.status);
        }
        self.project_settled_inspector(cx);
        self.retire_stale_context(cx);
        if let Some(tree) = cx.tree.as_deref_mut() {
            if let Some(nodes) = self.mounted.as_mut().and_then(|mount| mount.new_inspector_commands.take()) {
                for (node, key) in nodes.into_iter().zip([APPLY, CANCEL]) {
                    cx.app.bind_action_button(tree, node, ActionExposure::new(key.request(()), ActionTarget::contextual()))
                        .expect("ordinary mounted inspector action Button");
                }
            }
            self.project_context_row(tree);
            self.project_menus(tree, Some(cx.app));
        }
        if let Some(form) = self
            .mounted
            .as_mut()
            .and_then(|mount| mount.inspector.as_mut())
        {
            form.sync_choices(cx)
                .expect("live task form choices synchronize at the post-route owner boundary");
        }
        self.publish_command_facts(cx);
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        if let Some(mount) = &mut self.mounted {
            mount.project(tree, &self.model, &self.status);
        }
        self.project_menus(tree, None);
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}
