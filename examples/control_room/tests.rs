use super::*;
use halcyon::core::widget_tree::WidgetTree;

mod density_usability;
mod feedback;
mod form_columns;
mod groups;
mod numeric_input;
mod slider_rows;
mod variants;
mod window_fit;

#[test]
fn control_room_theme_menu_routes_explicit_choices_and_retains_the_mounted_workspace() {
    use halcyon::{
        core::{
            app::{AppContext, AppRoot, EngineTicker, FrameReason, FrameTime, RetainedSceneTestHarness},
            event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, WindowId},
            event_router::EventRouter,
            icons::builtin_registry,
            input_fusion::InputFusion,
            math::Point,
            scene::SceneNode,
            theme::{DensityMode, Theme},
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::{dropdown_menu::DropdownMenu, screen_host::ScreenHost, split_pane::SplitPane, text_field::TextField},
    };

    struct Fixture {
        app:         AppRoot,
        tree:        WidgetTree,
        root:        NodeId,
        frames:      RetainedSceneTestHarness,
        text:        FontManagerTextEngine,
        router:      EventRouter,
        domains:     InteractionDomains,
        previous:    Theme,
        ticker:      EngineTicker,
        fusion:      InputFusion,
        frame_index: u64,
    }

    impl Fixture {
        fn flush(&mut self) {
            self.app.flush_pending_actions_all(&mut self.tree);
        }

        fn frame(&mut self) {
            self.app.rebuild_active_view(&mut self.tree);
            self.flush();

            let theme = self.app.context.theme.clone();
            if theme != self.previous {
                self.tree.invalidate_theme(self.root, &self.previous, &theme);
                self.previous = theme.clone();
            }

            self.ticker.begin_frame();
            let settlement = halcyon::core::app::settle_test_widget_availability(
                &mut self.tree,
                &mut self.router,
                &mut self.fusion,
                self.domains.primary_state_mut(),
                &mut self.app.context.registry.binding_registry,
                &mut self.text,
            );
            assert!(settlement.rejected.is_empty());
            self.tree
                .process_composite_choice_work(&mut self.router, self.domains.primary_state_mut(), &mut self.text, self.frame_index * 16);

            self.frame_index += 1;
            let time = FrameTime {
                now:         web_time::Instant::now(),
                dt:          std::time::Duration::from_millis(16),
                frame_index: self.frame_index,
                reason:      FrameReason::Input,
            };
            self.frames.frame_with_gesture_sessions(
                &mut self.tree,
                self.root,
                Constraints::tight(Size::new(1920.0, 1080.0)),
                &theme,
                &mut self.text,
                &builtin_registry(),
                &time,
                None,
                &mut self.domains,
                WindowId::PRIMARY,
                &mut self.router,
                &mut self.fusion,
            );
            self.tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 1920.0, 1080.0));
            halcyon::core::app::post_layout_populate_input_projections(&mut self.tree);
        }

        fn route(&mut self, event: FusedInputEvent) {
            let root = self.app.active_input_root_node();
            self.router.route_input_event(
                &mut self.tree,
                event,
                Some(root),
                &mut self.text,
                None,
                self.domains.primary_state_mut(),
                &mut self.app.context.registry.binding_registry,
            );
        }

        fn click(&mut self, pos: Point) {
            self.route(FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            });
            self.route(FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            });
        }
    }

    fn menu_text(nodes: &[SceneNode], caption: &str) -> Option<Point> {
        nodes.iter().find_map(|node| match node {
            // The menu painter clips each caption to its actual row compartment.
            SceneNode::Clip(clip) if clip.children.iter().any(|child| matches!(child, SceneNode::Text(text) if text.text == caption)) => {
                Some(clip.rect.center())
            }
            SceneNode::Clip(clip) => menu_text(&clip.children, caption),
            SceneNode::Layer(layer) => menu_text(&layer.children, caption),
            _ => None,
        })
    }

    for theme in [
        Theme::dark_with_density(DensityMode::Comfortable),
        Theme::light_with_density(DensityMode::Comfortable),
    ] {
        let room = ControlRoom::new(Page::Rows);
        let shared = room.model.clone();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
        app.push_screen(Box::new(room));
        let mut f = Fixture {
            app,
            tree,
            root,
            frames: RetainedSceneTestHarness::new(),
            text: FontManagerTextEngine::new(),
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            previous: theme,
            ticker: EngineTicker::new(web_time::Instant::now()),
            fusion: InputFusion::new(),
            frame_index: 0,
        };
        f.frame();
        shared.lock().unwrap().edit_text(model::FieldKey("validation.high"), "84.5".into()).unwrap();
        f.frame();

        let editor_node = f
            .tree
            .iter_nodes()
            .find_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<TextField>()
                    .is_some_and(|field| field.text() == "84.5")
                    .then_some(id)
            })
            .unwrap();
        let editor = f.tree.widget_handle::<TextField>(editor_node).unwrap();
        let editor_identity = f.tree.widget_id_for_node(editor_node).unwrap();
        let revision = shared.lock().unwrap().revision;
        let panes = || {
            f.tree
                .iter_nodes()
                .filter_map(|(id, node)| node.widget().as_any().downcast_ref::<SplitPane>().map(|pane| (id, pane.preferred_ratios())))
                .collect::<Vec<_>>()
        };
        let original_panes = panes();
        let trigger_node = f
            .tree
            .iter_nodes()
            .find_map(|(id, node)| {
                (node.widget().as_any().is::<DropdownMenu>() && f.tree.get_absolute_paint_rect(id).is_some_and(|rect| rect.y < 40.0)).then_some(id)
            })
            .unwrap();
        let trigger = f.tree.widget_handle::<DropdownMenu>(trigger_node).unwrap();
        let owner = f.tree.widget_id_for_node(trigger_node).unwrap();
        let center = f.tree.get_absolute_paint_rect(trigger_node).unwrap().center();
        assert_eq!(f.tree.hit_test(center.x, center.y).map(|hit| hit.widget_id), Some(owner));

        // Opening and ordinary Escape dismissal choose nothing and retain the offer.
        f.click(center);
        f.frame();
        assert!(f.tree.read_widget(&trigger, |menu| menu.window_menu_open()).unwrap());
        let session = f.tree.read_widget(&trigger, |menu| menu.action_session()).unwrap();
        f.flush();
        assert_eq!(f.tree.read_widget(&trigger, |menu| menu.action_session()).unwrap(), session);

        f.route(FusedInputEvent::KeyDown {
            window_id:    WindowId::PRIMARY,
            time:         web_time::Instant::now(),
            key_code:     KeyCode::Escape,
            physical_key: PhysicalKeyCode::Escape,
            reservation:  None,
            modifiers:    Modifiers::default(),
            repeat:       false,
        });
        f.route(FusedInputEvent::KeyUp {
            window_id:    WindowId::PRIMARY,
            time:         web_time::Instant::now(),
            key_code:     KeyCode::Escape,
            physical_key: PhysicalKeyCode::Escape,
            reservation:  None,
            modifiers:    Modifiers::default(),
        });
        f.frame();
        assert!(!f.tree.read_widget(&trigger, |menu| menu.window_menu_open()).unwrap());

        for choice in [
            theme_menu::ThemeChoice::Light,
            theme_menu::ThemeChoice::Light,
            theme_menu::ThemeChoice::Dark,
            theme_menu::ThemeChoice::System,
            theme_menu::ThemeChoice::Dark,
        ] {
            f.click(center);
            f.frame();
            let fragment = f.frames.overlay_fragment(owner).expect("ordinary prepared theme popup");
            let caption = match choice {
                theme_menu::ThemeChoice::Light => "Light",
                theme_menu::ThemeChoice::Dark => "Dark",
                theme_menu::ThemeChoice::System => "System",
            };
            let point = menu_text(&fragment, caption).expect("complete theme leaf in the actual popup");

            let previous_choice = theme_menu::ThemeChoice::selected(&f.app.context);
            f.click(point);
            assert!(!f.tree.read_widget(&trigger, |menu| menu.window_menu_open()).unwrap(), "a genuine leaf closes immediately");

            // The sink is drained after the frozen LocalCommands cutoff. Its
            // command settles at the next ordinary checkpoint, once.
            f.frame();
            assert_eq!(theme_menu::ThemeChoice::selected(&f.app.context), previous_choice);
            f.frame();
            assert_eq!(theme_menu::ThemeChoice::selected(&f.app.context), choice);

            let settled = f.app.context.theme.clone();
            f.frame();
            assert_eq!(f.app.context.theme, settled, "the drained choice has no second execution");
            assert_eq!(f.app.context.theme.density, DensityMode::Comfortable);
            assert_eq!(f.tree.resolve_widget(&editor).unwrap(), editor_node);
            assert_eq!(f.tree.widget_id_for_node(editor_node), Some(editor_identity));
            assert_eq!(f.tree.read_widget(&editor, |field| field.text().to_owned()).unwrap(), "84.5");
            let current_panes = f
                .tree
                .iter_nodes()
                .filter_map(|(id, node)| node.widget().as_any().downcast_ref::<SplitPane>().map(|pane| (id, pane.preferred_ratios())))
                .collect::<Vec<_>>();
            assert_eq!(current_panes, original_panes);

            let state = shared.lock().unwrap();
            assert_eq!(state.page, Page::Rows);
            assert_eq!(state.revision, revision);
            assert_eq!(state.fields[&model::FieldKey("validation.high")].raw, "84.5");
        }

        let mut offer = theme_menu::ThemeMenu::new();
        f.app.context.follow_system_theme(Theme::light(), Theme::dark());
        let selected = theme_menu::ThemeChoice::selected(&f.app.context);
        let items = offer.prepare(selected).unwrap();
        assert!(matches!(
            &items[2],
            halcyon::model::menu_item::MenuItem::ActionRow {
                icon: Some(halcyon::core::icon::IconId::CHECK),
                ..
            }
        ));
        assert!(offer.prepare(selected).is_none(), "unchanged closed facts are a no-op");
    }
}

#[test]
fn control_room_peer_headers_share_their_bottom_seam_in_both_palettes() {
    use halcyon::{
        core::{
            app::{EngineTicker, RetainedSceneTestHarness, compute_absolute_paint_rects, compute_absolute_positions, layout_tree},
            icons::builtin_registry,
            math::Point,
            rect_authority::LayoutAuthorityGuard,
            theme::{DensityMode, Theme},
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };
    let shared = Model::shared(Page::Console);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
    let snapshot = shared.lock().unwrap().clone();
    ui.project(&mut tree, &snapshot);
    let mut frames = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new();
    let mut ticker = EngineTicker::new(web_time::Instant::now());

    for density in [
        DensityMode::Compact,
        DensityMode::Regular,
        DensityMode::Comfortable,
        DensityMode::Intermediate30,
    ] {
        for theme in [Theme::dark_with_density(density), Theme::light_with_density(density)] {
            tree.mark_subtree_dirty(root);
            ui.project_theme(&mut tree, &theme, &snapshot);
            ticker.begin_frame();
            {
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), &theme, &mut text, None);
                compute_absolute_positions(&mut tree, root, Point::zero());
                compute_absolute_paint_rects(&mut tree, root, Point::zero());
                tree.compute_viewports(root);
            }

            frames.frame(&mut tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), &theme, &mut text, &builtin_registry());
            let mut seam = None;
            for title in ["Master–detail", "Live telemetry", "Inspector"] {
                let label = tree
                    .iter_nodes()
                    .find_map(|(id, node)| {
                        node.widget()
                            .as_any()
                            .downcast_ref::<Label>()
                            .is_some_and(|label| label.text == title)
                            .then_some(id)
                    })
                    .unwrap();
                let header = tree.parent(label).unwrap();
                let rect = tree.get_absolute_paint_rect(header).unwrap();
                assert_eq!(rect.height, 30.0, "{title} / {density:?}");
                if let Some(bottom) = seam {
                    assert_eq!(rect.bottom(), bottom, "peer bottom seams / {density:?}");
                }

                seam = Some(rect.bottom());
                for child in tree.children(header) {
                    let child_rect = tree.get_absolute_paint_rect(child).unwrap();
                    assert!(
                        child_rect.y >= rect.y && child_rect.bottom() <= rect.bottom(),
                        "uncut header content: {title} / {density:?}: {child_rect:?} / {rect:?}"
                    );
                    assert_eq!(child_rect.center().y, rect.center().y);
                }
            }
        }
    }
}

#[allow(unused_imports)]
pub(crate) use variants::assert_variant_aggregate_requests;

#[test]
fn control_room_retained_lists_are_real_leaf_controls_from_the_shared_offers() {
    use halcyon::{
        model::{menu_item::MenuItem, selection_resolver::OptionId},
        widgets::{choice_list::ChoiceList, menu_list::MenuList},
    };
    let shared = Model::shared(Page::Anatomy);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
    let snapshot = shared.lock().unwrap().clone();
    ui.project(&mut tree, &snapshot);
    let lists: Vec<_> = tree
        .iter_nodes()
        .filter(|(_, node)| node.widget().as_any().is::<ChoiceList>() || node.widget().as_any().is::<MenuList>())
        .map(|(id, _)| id)
        .collect();
    assert_eq!(lists.len(), 2);
    for id in lists {
        assert!(tree.children(id).is_empty(), "the public list does not hide substitute row Buttons");
    }
    let choice_node = tree
        .iter_nodes()
        .find_map(|(id, node)| node.widget().as_any().is::<ChoiceList>().then_some(id))
        .unwrap();
    let choice = tree.widget_handle::<ChoiceList>(choice_node).unwrap();
    assert_eq!(tree.read_widget(&choice, |list| list.current()).unwrap(), Some(OptionId::from_raw(407)));

    // The sample model stores ordinals; neither presentation uses them as IDs.
    for (ordinal, raw) in [101, 407, 907, 1501, 2207, 4001].into_iter().enumerate() {
        let snapshot = {
            let mut model = shared.lock().unwrap();
            model.set_value(model::FieldKey("menu.control"), model::Value::Choice(ordinal)).unwrap();
            model.clone()
        };
        ui.project(&mut tree, &snapshot);
        let id = OptionId::from_raw(raw);
        assert_eq!(tree.read_widget(&choice, |list| list.current()).unwrap(), Some(id));
        let requests = ui.choice_selection_requests(&tree, &snapshot);
        if ordinal == 1 {
            assert!(requests.is_empty(), "the initially accepted sparse identity is a no-op");
        } else {
            assert_eq!(requests.len(), 1);
            assert_eq!(requests[0].1, id, "popup projection uses the same explicit offer mapping");
        }
    }

    let commands = tree
        .iter_nodes()
        .find_map(|(_, node)| node.widget().as_any().downcast_ref::<MenuList>())
        .unwrap();
    assert_eq!(commands.items().iter().filter(|row| matches!(row, MenuItem::Separator)).count(), 2);
    let ids: Vec<_> = commands
        .items()
        .iter()
        .filter_map(|row| match row {
            MenuItem::ActionRow { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(ids, [1, 2, 3, 4, 5, 6]);
    assert!(matches!(commands.items().last(), Some(MenuItem::ActionRow { disabled: true, .. })));
}

#[test]
fn control_room_menu_visibility_withholds_the_live_competing_subtree_without_a_model_change() {
    use halcyon::{
        core::{
            app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree, paint_tree},
            event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, WindowId},
            event_router::EventRouter,
            icon::IconRegistry,
            math::Point,
            rect_authority::{LayoutAuthorityGuard, PaintAuthorityGuard},
            theme::Theme,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::binding_registry::BindingRegistry,
        widgets::{combo_box::ComboBox, dropdown_menu::DropdownMenu},
    };
    struct Fixture {
        tree:     WidgetTree,
        root:     halcyon::core::widget_tree::NodeId,
        ui:       ui::Ui,
        text:     FontManagerTextEngine,
        ticker:   EngineTicker,
        router:   EventRouter,
        domains:  InteractionDomains,
        bindings: BindingRegistry,
    }
    impl Fixture {
        fn frame(&mut self, theme: &Theme) {
            self.ui.observe_presentations(&mut self.tree);
            self.ticker.begin_frame();
            {
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(&mut self.tree, self.root, Constraints::tight(Size::new(1920.0, 1016.0)), theme, &mut self.text, None);
                compute_absolute_positions(&mut self.tree, self.root, Point::zero());
                compute_absolute_paint_rects(&mut self.tree, self.root, Point::zero());
                self.tree.compute_viewports(self.root);
            }
            self.tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 1920.0, 1016.0));
            let _paint = PaintAuthorityGuard::enter();
            let state = self.domains.primary_state();
            let _ = paint_tree(
                &self.tree,
                self.root,
                theme,
                &mut self.text,
                &IconRegistry::new(&[]),
                0,
                &Default::default(),
                &Default::default(),
                1.0,
                None,
                &mut Vec::new(),
                None,
                state.focus_manager.focused(),
                state.keyboard_mode,
            );
        }
        fn route(&mut self, event: FusedInputEvent) {
            self.router
                .route_input_event(&mut self.tree, event, Some(self.root), &mut self.text, None, self.domains.primary_state_mut(), &mut self.bindings);
        }
        fn click(&mut self, pos: Point) {
            self.route(FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            });
            self.route(FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time: web_time::Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            });
        }
        fn escape(&mut self) {
            self.route(FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         web_time::Instant::now(),
                key_code:     KeyCode::Escape,
                physical_key: PhysicalKeyCode::Unknown,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            });
        }
    }
    for theme in [Theme::dark(), Theme::light()] {
        let shared = Model::shared(Page::Anatomy);
        let actions: Actions = Rc::new(|_| {});
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
        let snapshot = shared.lock().unwrap().clone();
        ui.project(&mut tree, &snapshot);
        let mut f = Fixture {
            tree,
            root,
            ui,
            text: FontManagerTextEngine::new(),
            ticker: EngineTicker::new(web_time::Instant::now()),
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            bindings: BindingRegistry::new(),
        };
        f.frame(&theme);
        let count = f.tree.iter_nodes().count();
        let combo = f
            .tree
            .iter_nodes()
            .find_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<ComboBox>()
                    .filter(|combo| combo.input_text() == "Pressure control")
                    .map(|_| id)
            })
            .unwrap();
        let actions = f
            .tree
            .iter_nodes()
            .find_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .is::<DropdownMenu>()
                    .then(|| (id, f.tree.get_absolute_paint_rect(id).unwrap()))
                    .filter(|(_, rect)| rect.x > 1300.0 && rect.x < 1600.0)
                    .map(|(id, _)| id)
            })
            .unwrap();
        for trigger in [combo, actions] {
            let pinned = f
                .tree
                .iter_nodes()
                .find_map(|(id, node)| {
                    let widget = node.widget().as_any();
                    (if trigger == combo {
                        widget.is::<halcyon::widgets::choice_list::ChoiceList>()
                    } else {
                        widget.is::<halcyon::widgets::menu_list::MenuList>()
                    })
                    .then_some(id)
                })
                .unwrap();
            let pinned_owner = f.tree.widget_id_for_node(pinned).unwrap();
            let mut chain = halcyon::core::event::FocusManager::new();
            chain.rebuild_focus_chain(&f.tree, f.root);
            let eligible = chain.focus_chain().contains(&pinned_owner);
            let original = f.tree.get_absolute_paint_rect(pinned).unwrap();
            assert!(original.width > 0.0);
            if trigger == combo {
                let trigger = f.tree.get_absolute_paint_rect(combo).unwrap();
                assert_eq!(original.x, trigger.x);
                assert_eq!(original.width, trigger.width, "the retained choice face shares the trigger's label axis");
                assert_eq!(original.height, 182.0);
            }

            f.click(f.tree.get_absolute_paint_rect(trigger).unwrap().center());
            f.frame(&theme);
            if trigger == combo {
                assert_eq!(
                    f.tree
                        .read_widget(&f.tree.widget_handle::<ComboBox>(combo).unwrap(), |combo| combo.selected_option())
                        .unwrap(),
                    Some(halcyon::model::selection_resolver::OptionId::from_raw(407))
                );
                let trigger = f.tree.get_absolute_paint_rect(combo).unwrap();
                // Same authored unavailable slot as the pinned row. Its full
                // row remains shielding content, without a fabricated identity.
                f.click(Point::new(trigger.x + 12.0, trigger.bottom() + 3.0 + 4.0 + 5.0 * 24.0 + 6.0 + 12.0));
                f.frame(&theme);
                assert!(
                    f.tree
                        .read_widget(&f.tree.widget_handle::<ComboBox>(combo).unwrap(), |combo| combo.is_popup_visible())
                        .unwrap()
                );
                assert_eq!(
                    f.tree
                        .read_widget(&f.tree.widget_handle::<ComboBox>(combo).unwrap(), |combo| combo.selected_option())
                        .unwrap(),
                    Some(halcyon::model::selection_resolver::OptionId::from_raw(407))
                );
            }
            chain.rebuild_focus_chain(&f.tree, f.root);
            assert!(!chain.focus_chain().contains(&pinned_owner), "withheld menu specimens cannot keep keyboard targets");
            assert_ne!(
                f.tree.hit_test(original.center().x, original.center().y).map(|hit| hit.widget_id),
                Some(pinned_owner),
                "the competing sample has no residual hit target"
            );
            assert!(
                f.tree
                    .get_absolute_paint_rect(pinned)
                    .is_none_or(|rect| rect.width == 0.0 || rect.height == 0.0),
                "the sample's actual retained branch is withheld"
            );
            assert_eq!(f.tree.iter_nodes().count(), count, "opening a menu does not rebuild either sample");
            f.escape();
            f.frame(&theme);
            assert_eq!(shared.lock().unwrap().revision, snapshot.revision);
            assert_eq!(f.tree.get_absolute_paint_rect(pinned).unwrap(), original, "dismissal restores the same branch without another command");
            chain.rebuild_focus_chain(&f.tree, f.root);
            assert_eq!(chain.focus_chain().contains(&pinned_owner), eligible);
        }
    }
}

#[test]
fn control_room_concluding_anatomy_spinner_uses_its_full_ordinary_allocation() {
    use halcyon::{
        core::{
            app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree, paint_tree},
            event::KeyboardAuthorityMode,
            icon::IconRegistry,
            math::Point,
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::spin_box::SpinBox,
    };
    let shared = Model::shared(Page::Anatomy);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let _ui = sheets::mount(&mut tree, root, &shared, &actions);
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    let mut text = FontManagerTextEngine::new();
    for theme in [Theme::dark(), Theme::light()] {
        ticker.begin_frame();
        {
            let _layout = LayoutAuthorityGuard::enter();
            layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), &theme, &mut text, None);
            compute_absolute_positions(&mut tree, root, Point::zero());
            compute_absolute_paint_rects(&mut tree, root, Point::zero());
            tree.compute_viewports(root);
        }

        let (node, _) = tree.iter_nodes().find(|(_, node)| node.widget().as_any().is::<SpinBox>()).unwrap();
        let rect = tree.get_rect(node).unwrap();
        assert_eq!((rect.width, rect.height), (150.0, 26.0));
        assert_eq!(tree.get_absolute_xy(node).unwrap().x, 166.0);
        let editor = tree
            .children(node)
            .into_iter()
            .find(|child| tree.node(*child).unwrap().widget().as_any().is::<halcyon::widgets::text_field::TextField>())
            .expect("ordinary retained numeric editor child");
        let numeric = tree.get_absolute_paint_rect(editor).unwrap();
        assert_eq!((numeric.x, numeric.height), (166.0, 26.0));
        assert!((28.0..32.0).contains(&(300.0 - numeric.right())), "measured short-unit slot");
        let scene = {
            let _paint = halcyon::core::rect_authority::PaintAuthorityGuard::enter();
            paint_tree(
                &tree,
                root,
                &theme,
                &mut text,
                &IconRegistry::new(&[]),
                0,
                &Default::default(),
                &Default::default(),
                1.0,
                None,
                &mut Vec::new(),
                None,
                None,
                KeyboardAuthorityMode::Navigation,
            )
            .0
        };
        fn inspect(nodes: &[halcyon::core::scene::SceneNode], numeric: RectF, arrows: &mut Vec<RectF>, unit: &mut bool) {
            use halcyon::core::scene::SceneNode;
            for node in nodes {
                match node {
                    SceneNode::Clip(clip) => {
                        if clip
                            .children
                            .iter()
                            .any(|node| matches!(node, SceneNode::Text(text) if text.text == "rpm" && text.font_size == 12.0))
                            && clip.rect.x == numeric.right()
                            && clip.rect.right() == 300.0
                            && clip.rect.y == numeric.y
                        {
                            *unit = true;
                        }
                        inspect(&clip.children, numeric, arrows, unit);
                    }
                    SceneNode::RetainedFragment(fragment) => inspect(&fragment.children, numeric, arrows, unit),
                    SceneNode::Scroll(scroll) => inspect(&scroll.children, numeric, arrows, unit),
                    SceneNode::Layer(layer) => inspect(&layer.children, numeric, arrows, unit),
                    SceneNode::Path(path) => {
                        let bounds = path.path.bounds();
                        if bounds.x >= 300.0 && bounds.right() <= 316.0 && bounds.y >= numeric.y && bounds.bottom() <= numeric.bottom() {
                            arrows.push(bounds);
                        }
                    }
                    _ => {}
                }
            }
        }
        let (mut arrows, mut unit) = (Vec::new(), false);
        inspect(&scene.root, numeric, &mut arrows, &mut unit);
        assert!(unit, "rpm is painted in its own slot inside the real numeric body");
        assert_eq!(arrows.len(), 2);
        assert!(
            arrows
                .iter()
                .all(|arrow| arrow.width == 7.0 && arrow.height == 4.0 && arrow.center().x == 308.0)
        );
    }
}

#[test]
fn control_room_reference_offsets_convert_units_link_deltas_and_refuse_partial_conversion() {
    use model::{FieldKey, Value};
    let shared = Model::shared(Page::Rows);
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let actions: Actions = Rc::new(|_| {});
    let _ui = sheets::mount(&mut tree, root, &shared, &actions);
    let mut model = shared.lock().unwrap();
    assert_eq!(model.fields[&FieldKey("vector.gx")].raw, "56.92361");
    assert_eq!(model.fields[&FieldKey("vector.ax")].raw, "-2.4");
    assert_eq!(model.fields[&FieldKey("quaternion.y")].raw, "0.3827");
    model.set_value(FieldKey("vector.offset.unit"), Value::Choice(1)).unwrap();
    assert_eq!(model.fields[&FieldKey("vector.tx")].raw, "3.00");
    model.edit_text(FieldKey("vector.tx"), "3.50".into()).unwrap();
    assert_eq!(model.fields[&FieldKey("vector.ty")].raw, "4.50");
    assert_eq!(model.fields[&FieldKey("vector.tz")].raw, "2.50");
    model.undo_draft().unwrap();
    assert_eq!(model.fields[&FieldKey("vector.tx")].raw, "3.00");
    assert_eq!(model.fields[&FieldKey("vector.ty")].raw, "4.00");
    model.set_value(FieldKey("vector.offset.link"), Value::Flag(false)).unwrap();
    model.edit_text(FieldKey("vector.tx"), "-".into()).unwrap();
    assert!(model.set_value(FieldKey("vector.offset.unit"), Value::Choice(0)).is_err());
    assert_eq!(model.fields[&FieldKey("vector.offset.unit")].value.choice(), 1);
    assert_eq!(model.fields[&FieldKey("vector.tx")].raw, "-");
}

#[test]
fn control_room_reference_density_frames_and_table_rows_end_at_their_measured_bounds() {
    use halcyon::{
        core::{
            app::{EngineTicker, compute_absolute_positions, layout_tree},
            math::Point,
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::groupbox::GroupBox,
    };
    let shared = Model::shared(Page::Density);
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let actions: Actions = Rc::new(|_| {});
    let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    let mut text = FontManagerTextEngine::new();
    for theme in [Theme::dark(), Theme::light()] {
        let state = shared.lock().unwrap().clone();
        ui.project(&mut tree, &state);
        ui.project_theme(&mut tree, &theme, &state);
        ticker.begin_frame();
        {
            let _guard = LayoutAuthorityGuard::enter();
            layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), &theme, &mut text, None);
            compute_absolute_positions(&mut tree, root, Point::zero());
        }

        let frames: Vec<_> = tree
            .iter_nodes()
            .filter_map(|(id, node)| node.widget().as_any().is::<GroupBox>().then_some(id))
            .collect();
        assert_eq!(frames.len(), 2);
        for (id, y) in frames.iter().zip([135.0, 231.0]) {
            let rect = tree.get_rect(*id).unwrap();
            let xy = tree.get_absolute_xy(*id).unwrap();
            assert_eq!((xy.x, xy.y + 40.0, rect.width), (632.0, y, 294.0));
            assert!((80.0..=81.0).contains(&rect.height), "the real legend and 58px body fit the reserved 81px without forcing a paint size: {rect:?}");
            assert!(xy.y + 40.0 + rect.height < 372.0);
        }

        use halcyon::core::{
            event::KeyboardAuthorityMode,
            icons::builtin_registry,
            scene::{SceneBuilder, SceneNode},
            widget::PaintContext,
        };
        let mut scene = SceneBuilder::new();
        let icons = builtin_registry();
        let timeline = Default::default();
        let values = Default::default();
        let mut overlays = Vec::new();
        let mut tooltips = Vec::new();
        let mut cx = PaintContext::new(
            &tree,
            &mut scene,
            &theme,
            &mut text,
            &icons,
            0,
            &timeline,
            &values,
            &mut overlays,
            &mut tooltips,
            1.0,
            None,
            KeyboardAuthorityMode::Navigation,
        );
        let tables: Vec<_> = tree
            .iter_nodes()
            .filter_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<halcyon::widgets::readout::ReadoutTable>()
                    .map(|table| (id, table))
            })
            .collect();
        assert_eq!(tables.len(), 3);
        for (id, table) in tables {
            let xy = tree.get_absolute_xy(id).unwrap();
            let rect = tree.get_rect(id).unwrap();
            table.paint_table(&mut cx, RectF::new(xy.x, xy.y + 40.0, rect.width, rect.height));
        }
        fn emitted_rows(nodes: &[SceneNode], clip: Option<RectF>, output: &mut Vec<(String, RectF)>) {
            for node in nodes {
                match node {
                    SceneNode::Text(text) => output.push((text.text.clone(), clip.expect("actual table text clip"))),
                    SceneNode::Clip(node) => emitted_rows(&node.children, clip.map_or(Some(node.rect), |clip| clip.intersection(&node.rect)), output),
                    _ => {}
                }
            }
        }
        let mut rows = Vec::new();
        emitted_rows(&scene.build().root, None, &mut rows);
        for (name, left, right, bottom) in [("CVP", 0.0, 638.0, 1030.0), ("T1", 638.0, 1276.0, 1043.0), ("ABP S", 1276.0, 1920.0, 1030.0)] {
            let (_, clip) = rows
                .iter()
                .find(|(text, clip)| text == name && clip.x >= left && clip.x < right)
                .expect("actual emitted final table caption");
            assert_eq!(clip.bottom(), bottom);
        }
    }
}

#[test]
fn control_room_restored_modal_seeds_readouts_before_any_action_and_fits_its_units() {
    use halcyon::{
        core::{
            app::{EngineTicker, layout_tree},
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };
    let shared = Model::shared(Page::Forms);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = ui::Ui::default();
    sheets::modal_content(&mut tree, root, &shared, &actions, &mut ui, commands::DialogKind::Setpoint, true);
    let mut values: Vec<_> = tree
        .iter_nodes()
        .filter_map(|(_, node)| {
            node.widget()
                .as_any()
                .downcast_ref::<halcyon::widgets::readout::ValueReadout>()
                .map(|value| value.value().to_owned())
        })
        .collect();
    values.sort();
    assert_eq!(values, ["+4.5", "62.0", "66.5"]);
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    ticker.begin_frame();
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, Constraints::tight(Size::new(328.0, 394.0)), &Theme::light(), &mut FontManagerTextEngine::new(), None);
    }

    let (id, _) = tree
        .iter_nodes()
        .find(|(_, node)| {
            node.widget()
                .as_any()
                .downcast_ref::<halcyon::widgets::text_field::TextField>()
                .is_some_and(|field| field.affixes().suffix == "bar/min")
        })
        .expect("the ordinary ramp-rate field");
    let clip = form_columns::affix_run_fits(&tree, id, &Theme::light(), &mut FontManagerTextEngine::new(), "bar/min");
    assert!(clip.width > 35.0, "complete unit fits the real 328×394 modal: {clip:?}");
}

#[test]
fn control_room_restored_dialog_illustrations_occlude_and_reveal_the_same_background() {
    use halcyon::{
        core::{
            app::{EngineTicker, compute_absolute_positions, layout_tree},
            math::Point,
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };
    let model = Model::shared(Page::Forms);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = sheets::mount(&mut tree, root, &model, &actions);
    let rows: Vec<_> = tree
        .iter_nodes()
        .filter_map(|(id, node)| {
            node.widget()
                .as_any()
                .downcast_ref::<Label>()
                .filter(|label| {
                    [
                        "K-2101  Booster compressor",
                        "K-2102  Export compressor",
                        "P-2150A  Lube oil pump",
                        "P-2150B  Standby pump",
                    ]
                    .contains(&label.text.as_str())
                })
                .and_then(|_| tree.parent(id))
        })
        .collect();
    assert_eq!(rows.len(), 30);
    let identities: Vec<_> = rows.iter().map(|&id| tree.widget_id_for_node(id)).collect();
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    let mut text = FontManagerTextEngine::new();
    for visible in [true, false] {
        if !visible {
            let mut state = model.lock().unwrap();
            state.set_value(model::FieldKey("preview.setpoint"), model::Value::Flag(false)).unwrap();
            state.set_value(model::FieldKey("preview.trip"), model::Value::Flag(false)).unwrap();
        }

        let snapshot = model.lock().unwrap().clone();
        ui.project(&mut tree, &snapshot);
        ticker.begin_frame();
        {
            let _layout = LayoutAuthorityGuard::enter();
            layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), &Theme::dark(), &mut text, None);
            compute_absolute_positions(&mut tree, root, Point::zero());
        }

        let faces: Vec<_> = tree
            .iter_nodes()
            .filter_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<Button>()
                    .filter(|button| matches!(button.text.as_deref(), Some("Close Change compressor setpoint" | "Close Trip pump P-2150A")))
                    .and_then(|_| tree.parent(id))
                    .map(|frame| {
                        let xy = tree.get_absolute_xy(frame).unwrap();
                        let rect = tree.get_rect(frame).unwrap();
                        RectF::new(xy.x, xy.y, rect.width, rect.height)
                    })
            })
            .filter(|rect| rect.width > 0.0 && rect.height > 0.0)
            .collect();
        let mut clipped = 0;
        for &id in &rows {
            let rect = tree.get_rect(id).unwrap();
            assert_eq!(rect.height, 24.0, "the backdrop continues through both illustrated faces");
            let xy = tree.get_absolute_xy(id).unwrap();
            let row = RectF::new(xy.x, xy.y, rect.width, rect.height);
            let face = faces.iter().find(|face| row.intersection(face).is_some());
            let regions = face.map_or_else(
                || vec![row],
                |face| {
                    vec![
                        RectF::new(row.x, row.y, (face.x - row.x).max(0.0), row.height),
                        RectF::new(face.right(), row.y, (row.right() - face.right()).max(0.0), row.height),
                    ]
                },
            );
            let y = xy.y;
            let obscured = visible
                && [(162.0, 602.0), (640.0, 884.0)]
                    .iter()
                    .any(|&(top, bottom)| y < bottom && y + rect.height > top);
            assert_eq!(regions.len(), if obscured { 2 } else { 1 });
            assert_eq!(regions.iter().map(|rect| rect.width).sum::<f32>(), if obscured { 24.0 } else { 516.0 });
            clipped += usize::from(obscured);
        }

        assert_eq!(rows.iter().map(|&id| tree.widget_id_for_node(id)).collect::<Vec<_>>(), identities);
        if visible {
            assert!(clipped > 0 && clipped < 30);
        } else {
            assert_eq!(clipped, 0);
        }
    }
}

#[test]
fn control_room_restored_plan_rows_use_the_global_board_grid() {
    use halcyon::{
        core::{
            app::{EngineTicker, compute_absolute_positions, layout_tree},
            math::Point,
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::text_field::TextField,
    };
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    ticker.begin_frame();
    let model = Model::shared(Page::Forms);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = sheets::mount(&mut tree, root, &model, &actions);
    let snapshot = model.lock().unwrap().clone();
    ui.project(&mut tree, &snapshot);
    ui.project_theme(&mut tree, &halcyon::core::theme::Theme::dark(), &snapshot);
    let theme = Theme::dark();
    let mut text_engine = FontManagerTextEngine::new();
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), &theme, &mut text_engine, None);
        compute_absolute_positions(&mut tree, root, Point::zero());
    }

    let expected_start = 560.0 + 17.0 + form_columns::paired_plan_caption_width(&theme, &mut text_engine) + 10.0;
    let expected_right = 560.0 + 395.0;
    for (text, global_y) in [("RT-26-08814", 134.0), ("HN_VMAT_60Gy", 166.0), ("Head and neck · oropharynx", 198.0)] {
        let (id, _) = tree
            .iter_nodes()
            .find(|(_, node)| node.widget().as_any().downcast_ref::<TextField>().is_some_and(|field| field.text() == text))
            .expect("the actual worksheet input");
        let rect = tree.get_rect(id).unwrap();
        let position = tree.get_absolute_xy(id).unwrap();
        form_columns::close(position.x, expected_start);
        form_columns::close(position.x + rect.width, expected_right);
        form_columns::close(rect.width, expected_right - expected_start);
        assert_eq!(position.y + 40.0, global_y);
        assert_eq!(rect.height, 26.0);
    }

    let state = model.lock().unwrap();
    for key in [
        "plan.target",
        "plan.prescribe",
        "plan.schedule",
        "plan.grid.z",
        "plan.iso.z",
        "plan.uncertainty.longitudinal",
        "plan.review_match",
    ] {
        assert!(state.fields.contains_key(&model::FieldKey(key)), "real admitted field {key}");
    }
}

#[test]
fn control_room_restored_validation_recolors_the_same_editor_and_keeps_drafts() {
    use halcyon::{core::theme::Theme, widgets::text_field::TextField};
    let model = Model::shared(Page::Rows);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = sheets::mount(&mut tree, root, &model, &actions);
    let id = tree
        .iter_nodes()
        .find_map(|(id, node)| {
            node.widget()
                .as_any()
                .downcast_ref::<TextField>()
                .is_some_and(|field| field.text() == "96.0")
                .then_some(id)
        })
        .expect("invalid discharge limit editor");
    let handle = tree.widget_handle::<TextField>(id).unwrap();
    let identity = tree.widget_id_for_node(id);
    model.lock().unwrap().edit_text(model::FieldKey("validation.high"), "84.5".into()).unwrap();
    let snapshot = model.lock().unwrap().clone();
    for theme in [Theme::dark(), Theme::light(), Theme::dark()] {
        ui.project(&mut tree, &snapshot);
        ui.project_theme(&mut tree, &theme, &snapshot);
        assert_eq!(tree.resolve_widget(&handle).unwrap(), id);
        assert_eq!(tree.widget_id_for_node(id), identity);
        assert_eq!(tree.read_widget(&handle, |field| field.text().to_owned()).unwrap(), "84.5");
    }

    let state = model.lock().unwrap();
    assert!(state.fields.contains_key(&model::FieldKey("locked.trip")));
    assert!(state.fields.contains_key(&model::FieldKey("locked.manual")));
    assert!(state.fields[&model::FieldKey("permit.remarks")].raw.contains('\n'));
    assert_eq!(state.fields[&model::FieldKey("multi.dose")].raw, "60.0");
    assert_eq!(state.fields[&model::FieldKey("multi.fractions")].raw, "30");
    assert_eq!(state.fields[&model::FieldKey("multi.infusion")].raw, "4.5");
}

#[test]
fn control_room_point_selection_refreshes_the_existing_resident_checks() {
    use halcyon::{
        core::{
            app::{EngineTicker, compute_absolute_positions, layout_tree},
            math::Point,
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::checkbox::Checkbox,
    };
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    let mut text = FontManagerTextEngine::new();
    let model = Model::shared(Page::Console);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = sheets::mount(&mut tree, root, &model, &actions);
    let mut identities = Vec::new();
    for selected in [6, 1, 6] {
        model.lock().unwrap().select_point(Some(model::PointId(selected))).unwrap();
        let snapshot = model.lock().unwrap().clone();
        ui.project(&mut tree, &snapshot);
        ticker.begin_frame();
        {
            let _layout = LayoutAuthorityGuard::enter();
            layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), &Theme::dark(), &mut text, None);
            compute_absolute_positions(&mut tree, root, Point::zero());
        }

        let mut checks: Vec<_> = tree
            .iter_nodes()
            .filter_map(|(id, node)| {
                let checkbox = node.widget().as_any().downcast_ref::<Checkbox>()?;
                let position = tree.get_absolute_xy(id)?;
                (position.x < 30.0 && position.y > 600.0).then_some((id, position.y, checkbox.is_checked()))
            })
            .collect();
        checks.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert!(checks.len() >= 14, "real visible point checks: {checks:?}");
        assert_eq!(checks.iter().filter(|check| check.2).count(), 1);
        assert!(checks[selected as usize - 1].2, "selected {selected}, actual mounted check positions: {checks:?}");
        let current: Vec<_> = checks.iter().map(|check| check.0).collect();
        if identities.is_empty() {
            identities = current;
        } else {
            assert_eq!(current, identities, "selection retains the resident controls");
        }
    }
}

#[test]
fn control_room_selection_queues_choice_sync_without_seeding_a_mounted_editor() {
    let model = Model::shared(Page::Console);
    let actions: Actions = Rc::new(|_| {});
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = sheets::mount(&mut tree, root, &model, &actions);
    let initial = model.lock().unwrap().clone();
    ui.project(&mut tree, &initial);
    assert!(ui.choice_requests(&tree, &initial).is_empty());
    model.lock().unwrap().select_point(Some(model::PointId(1))).unwrap();
    let selected = model.lock().unwrap().clone();
    ui.project(&mut tree, &selected);
    let requests = ui.choice_requests(&tree, &selected);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].1.current_value, "Auto");
    assert_eq!(requests[0].1.options, model::MODES.map(|label| (label.into(), label.into())).to_vec());
    let before = tree.resolve_widget(&requests[0].0).unwrap();
    assert_eq!(tree.read_widget(&requests[0].0, |combo| combo.input_text().to_owned()).unwrap(), "Cascade");
    assert_eq!(tree.resolve_widget(&requests[0].0).unwrap(), before);
    // Applying this request belongs to ScreenContext::with_composite_editors,
    // exercised by the native selection witness, not a construction seed setter.
}

#[test]
fn control_room_header_and_asset_commands_have_their_real_hit_owner() {
    use halcyon::{
        core::{
            app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree},
            math::Point,
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    ticker.begin_frame();
    let model = Model::shared(Page::Console);
    let requests = Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = requests.clone();
    let actions: Actions = Rc::new(move |command| sink.borrow_mut().push(command));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut ui = sheets::mount(&mut tree, root, &model, &actions);
    let snapshot = model.lock().unwrap().clone();
    ui.project(&mut tree, &snapshot);
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(
            &mut tree,
            root,
            Constraints::tight(Size::new(1920.0, 1016.0)),
            &halcyon::core::theme::Theme::dark(),
            &mut FontManagerTextEngine::new(),
            None,
        );
        compute_absolute_positions(&mut tree, root, Point::zero());
        compute_absolute_paint_rects(&mut tree, root, Point::zero());
        tree.compute_viewports(root);
    }

    tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, 1920.0, 1016.0));
    for (x, y, caption) in [
        (1310.0, 15.0, Some("Live")),
        (1386.0, 15.0, Some("5m")),
        (1441.0, 15.0, Some("30m")),
        (1496.0, 15.0, Some("2h")),
    ] {
        let hit = tree.hit_test(x, y).expect("visible command hit");
        let node = tree.find_node_by_widget_id(hit.widget_id).unwrap();
        let widget = tree.node(node).unwrap().widget();
        let button = widget
            .as_any()
            .downcast_ref::<Button>()
            .unwrap_or_else(|| panic!("command {x},{y} hit {} at {:?}", widget.debug_type_name(), hit.absolute_bounds));
        assert_eq!(button.text.as_deref(), caption);
    }

    halcyon::core::app::post_layout_populate_input_projections(&mut tree);
    let hit = tree.hit_test_projected(100.0, 78.0).expect("ordinary equipment List projected hit");
    let node = tree.find_node_by_widget_id(hit.container_id).unwrap();
    let list = tree
        .node(node)
        .unwrap()
        .widget()
        .as_any()
        .downcast_ref::<halcyon::widgets::list::List>()
        .expect("the real equipment List");
    assert_eq!(list.item(hit.logical_index.unwrap()).unwrap().id, snapshot.assets[0].id);
    assert_eq!(hit.logical_item_id.unwrap().0, snapshot.assets[0].id.raw());
    let mut router = halcyon::core::event_router::EventRouter::new();
    let mut domains = halcyon::core::event::InteractionDomains::new();
    let mut bindings = halcyon::runtime::binding_registry::BindingRegistry::new();
    let mut text = FontManagerTextEngine::new();
    for down in [true, false] {
        use halcyon::core::event::{FusedInputEvent, PointerButton, PointerDevice, WindowId};
        let event = if down {
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        web_time::Instant::now(),
                pos:         Point::new(100.0, 78.0),
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            }
        } else {
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       Point::new(100.0, 78.0),
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            }
        };
        router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
    }
    assert_eq!(requests.borrow().len(), 1);
    assert!(matches!(requests.borrow()[0], Command::SelectAsset(0)));
    let _ = Theme::dark();
}

#[test]
fn control_room_square_command_has_one_named_stock_button() {
    use halcyon::{
        core::{
            app::{EngineTicker, layout_tree},
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    ticker.begin_frame();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    mount_square_command(&mut tree, root);
    let _layout = LayoutAuthorityGuard::enter();
    layout_tree(&mut tree, root, Constraints::tight(Size::new(26.0, 26.0)), &Theme::dark(), &mut FontManagerTextEngine::new(), None);
    let buttons: Vec<_> = tree
        .iter_nodes()
        .filter_map(|(id, node)| node.widget().as_any().is::<Button>().then_some(id))
        .collect();
    assert_eq!(buttons.len(), 1);
    assert_eq!(tree.get_rect(buttons[0]).unwrap().size(), Size::new(26.0, 26.0));
    assert!(tree.children(buttons[0]).is_empty());
}

fn mount_square_command(tree: &mut WidgetTree, root: NodeId) {
    let actions: Actions = Rc::new(|_| {});
    ui::icon_button(tree, root, halcyon::core::icon::IconId::PAUSE, "Pause", &actions, Command::Pause);
}

#[cfg(feature = "test-harness")]
pub(crate) fn assert_square_command_symbol(
    mut frame: impl FnMut(&mut WidgetTree, NodeId, &halcyon::core::theme::Theme) -> Vec<halcyon::core::scene::SceneNode>,
) {
    for theme in [halcyon::core::theme::Theme::dark(), halcyon::core::theme::Theme::light()] {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        mount_square_command(&mut tree, root);
        let nodes = frame(&mut tree, root, &theme);
        let buttons: Vec<_> = tree
            .iter_nodes()
            .filter_map(|(id, node)| node.widget().as_any().is::<Button>().then_some(id))
            .collect();
        assert_eq!(buttons.len(), 1);
        assert_eq!(tree.get_rect(buttons[0]).unwrap().size(), Size::new(26.0, 26.0));
        assert!(tree.children(buttons[0]).is_empty());
        let mut leaves = Vec::new();
        specimens::tests::leaves(&nodes, &mut leaves);
        let ink = leaves
            .iter()
            .filter_map(|node| if let halcyon::core::scene::SceneNode::Path(path) = node { Some(path.path.bounds()) } else { None })
            .reduce(|a, b| {
                let x = a.x.min(b.x);
                let y = a.y.min(b.y);
                RectF::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
            })
            .expect("actual registered symbol ink");
        let registry = halcyon::core::icons::builtin_registry();
        let definition = registry.get(halcyon::core::icon::IconId::PAUSE).unwrap();
        let source = definition
            .layers
            .iter()
            .map(|layer| layer.path.bounds())
            .reduce(|a, b| {
                let x = a.x.min(b.x);
                let y = a.y.min(b.y);
                RectF::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
            })
            .unwrap();
        let expected = RectF::new(
            5.0 + source.x * 16.0 / definition.viewbox_width,
            5.0 + source.y * 16.0 / definition.viewbox_height,
            source.width * 16.0 / definition.viewbox_width,
            source.height * 16.0 / definition.viewbox_height,
        );
        for (actual, expected) in [
            (ink.x, expected.x),
            (ink.y, expected.y),
            (ink.width, expected.width),
            (ink.height, expected.height),
        ] {
            assert!((actual - expected).abs() < 0.03, "the positioned ink uses the actual 16px slot: {ink:?}, {expected:?}");
        }
    }
}

#[test]
fn control_room_five_real_sheets_have_finite_geometry_and_palette_parity() {
    use halcyon::{
        core::{
            app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree, paint_tree},
            event::KeyboardAuthorityMode,
            icon::IconRegistry,
            math::Point,
            rect_authority::LayoutAuthorityGuard,
            theme::{DensityMode, Theme},
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    let mut text = FontManagerTextEngine::new();
    for page in Page::ALL {
        let model = Model::shared(page);
        let actions: Actions = Rc::new(|_| {});
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut ui = sheets::mount(&mut tree, root, &model, &actions);
        let snapshot = model.lock().unwrap().clone();
        ui.project(&mut tree, &snapshot);
        let ids: Vec<_> = tree.iter_nodes().map(|(id, _)| id).collect();
        let identities: Vec<_> = ids.iter().map(|&id| tree.widget_id_for_node(id)).collect();
        for density in [DensityMode::Compact, DensityMode::Regular, DensityMode::Comfortable] {
            let mut geometry = Vec::new();
            for dark in [true, false, true] {
                let theme = if dark { Theme::dark_with_density(density) } else { Theme::light_with_density(density) };
                ui.project_theme(&mut tree, &theme, &snapshot);
                ticker.begin_frame();
                // Explicit layout/paint qualification; App's deferred scroll and
                // publication boundary is exercised by the native witness.
                tree.mark_subtree_dirty(root);
                {
                    let _layout = LayoutAuthorityGuard::enter();
                    layout_tree(&mut tree, root, Constraints::tight(Size::new(1920.0, 1016.0)), &theme, &mut text, None);
                    compute_absolute_positions(&mut tree, root, Point::zero());
                    compute_absolute_paint_rects(&mut tree, root, Point::zero());
                    tree.compute_viewports(root);
                }

                {
                    let _paint = halcyon::core::rect_authority::PaintAuthorityGuard::enter();
                    let _scene = paint_tree(
                        &tree,
                        root,
                        &theme,
                        &mut text,
                        &IconRegistry::new(&[]),
                        0,
                        &Default::default(),
                        &Default::default(),
                        1.0,
                        None,
                        &mut Vec::new(),
                        None,
                        None,
                        KeyboardAuthorityMode::Navigation,
                    );
                }

                let current: Vec<_> = ids.iter().map(|&id| tree.get_rect(id).unwrap()).collect();
                if page == Page::Anatomy {
                    let spinner = tree
                        .iter_nodes()
                        .find_map(|(id, node)| node.widget().as_any().is::<halcyon::widgets::spin_box::SpinBox>().then_some(id))
                        .unwrap();
                    let bounds = tree.get_rect(spinner).unwrap();
                    let parent = tree.get_rect(tree.parent(spinner).unwrap()).unwrap();
                    assert!(
                        bounds.y >= -0.01 && bounds.bottom() <= parent.height + 0.01,
                        "the density-specific real control stays inside its retained group: {bounds:?} / {parent:?}"
                    );
                }
                if page == Page::Console {
                    let master = tree
                        .iter_nodes()
                        .filter_map(|(id, node)| node.widget().as_any().downcast_ref::<halcyon::widgets::list::List>().map(|list| (id, list)))
                        .next()
                        .expect("ordinary prepared equipment List");
                    let bounds = tree.get_rect(master.0).unwrap();
                    assert!(bounds.width > 100.0 && bounds.height > 0.0, "visible master content: {bounds:?}");
                    assert!(
                        (0..master.1.item_count())
                            .filter_map(|index| master.1.item(index))
                            .any(|item| { matches!(item.secondary.as_deref(), Some("Export compressor" | "Booster compressor")) })
                    );
                }

                assert!(
                    current
                        .iter()
                        .all(|r| [r.x, r.y, r.width, r.height].into_iter().all(f32::is_finite) && r.width >= 0.0 && r.height >= 0.0),
                    "{} {:?}",
                    page.title(),
                    density
                );
                if geometry.is_empty() {
                    geometry = current;
                } else {
                    assert_eq!(current, geometry, "palette geometry: {} {:?}", page.title(), density);
                }

                assert_eq!(
                    ids.iter().map(|&id| tree.widget_id_for_node(id)).collect::<Vec<_>>(),
                    identities,
                    "authored mounts survive private-part realization and density changes"
                );
            }
        }
    }
}

#[test]
fn control_room_entry_accepts_only_the_five_explicit_sheet_numbers() {
    assert_eq!(parse_page([]).unwrap(), Page::Console);
    for page in Page::ALL {
        assert_eq!(parse_page(["--page".into(), page.number().to_string()]).unwrap(), page);
    }

    assert!(parse_page(["--page".into(), "6".into()]).is_err());
    assert!(parse_page(["--unknown".into()]).is_err());
}

#[test]
fn control_room_all_five_sheets_mount_real_controls_without_replacing_model_drafts() {
    let model = Model::shared(Page::Console);
    let actions: Actions = Rc::new(|_| {});
    for page in Page::ALL {
        model.lock().unwrap().page = page;
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut ui = sheets::mount(&mut tree, root, &model, &actions);
        let snapshot = model.lock().unwrap().clone();
        ui.project(&mut tree, &snapshot);
        let controls = tree
            .iter_nodes()
            .filter(|(_, node)| node.widget().as_any().is::<Button>() || node.widget().as_any().is::<halcyon::widgets::text_field::TextField>())
            .count();
        assert!(controls >= 10, "{} has reachable ordinary controls", page.title());
        assert!(
            tree.iter_nodes()
                .all(|(_, node)| node.parent().is_some() || node.widget().as_any().is::<Flex>())
        );
    }
}
