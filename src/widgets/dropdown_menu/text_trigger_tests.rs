//! Independent ordinary controls using the same stock presentation.

use super::*;
use crate::{
    core::{
        app::{FrameReason, FrameTime, RetainedSceneTestHarness},
        event::{FusedInputEvent, InteractionDomains, PointerButtonsState, PointerDevice, WindowId},
        event_router::EventRouter,
        icons::builtin_registry,
        input_fusion::InputFusion,
        layout::EdgeInsets,
        math::Point,
        scene::SceneNode,
        theme::Theme,
        widget_tree::WidgetTree,
    },
    model::dropdown_menu::dropdown_menu_handle,
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::{
        choice_list::ChoiceList,
        combo_box::{ChoiceMenuRow, ComboBox},
        flex::Flex,
        menu_list::MenuList,
    },
};

struct Fixture {
    tree:        WidgetTree,
    root:        NodeId,
    node:        NodeId,
    text:        FontManagerTextEngine,
    router:      EventRouter,
    domains:     InteractionDomains,
    bindings:    BindingRegistry,
    frames:      RetainedSceneTestHarness,
    theme:       Theme,
    size:        Size,
    now:         web_time::Instant,
    frame_index: u64,
    fusion:      InputFusion,
}

impl Fixture {
    fn new(command: bool, theme: Theme, width: f32, scale: f32, enabled: bool) -> Self {
        let label = "Inventory actions";
        let widget: Box<dyn Widget> = if command {
            let (owner, _) = dropdown_menu_handle();
            let mut menu = DropdownMenu::new(owner, label);
            menu.set_actions(vec![MenuItem::ActionRow {
                id:       503,
                label:    "Inspect stock".into(),
                icon:     None,
                shortcut: None,
                disabled: false,
                submenu:  None,
            }]);
            menu.set_disabled(!enabled);
            Box::new(menu)
        } else {
            let mut choice = ComboBox::simple_with_values(vec![(label.into(), "inventory".into()), ("Reroute".into(), "route".into())]);
            choice.set_text_input_enabled(false);
            choice.set_input_text(label.into()).unwrap();
            choice.apply_availability_policy(enabled);
            Box::new(choice)
        };
        Self::from_widget(widget, theme, width, scale, 26.0)
    }
    fn from_widget(widget: Box<dyn Widget>, theme: Theme, width: f32, scale: f32, height: f32) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(Flex::column().with_padding(EdgeInsets {
                left:   7.25,
                top:    8.5,
                right:  0.0,
                bottom: 0.0,
            })),
            None,
            0,
        );
        let node = tree.add_child(root, widget, None, 0);
        tree.node_mut(node).unwrap().flex = crate::core::layout::FlexParams::fixed(height);
        let mut result = Self {
            tree,
            root,
            node,
            text: FontManagerTextEngine::new(),
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            bindings: BindingRegistry::new(),
            frames: RetainedSceneTestHarness::new_at_scale(scale),
            theme,
            size: Size::new(width + 7.25, 240.0),
            now: web_time::Instant::now(),
            frame_index: 0,
            fusion: InputFusion::new(),
        };
        result.frame();
        result
    }
    fn frame(&mut self) {
        self.frames.frame_with_appearance(
            &mut self.tree,
            self.root,
            Constraints::tight(self.size),
            &self.theme,
            &mut self.text,
            &builtin_registry(),
            &self.domains,
            WindowId::PRIMARY,
        );
    }
    fn interaction_frame(&mut self) {
        crate::core::app::test_begin_frame_layout_tracking();
        self.now += std::time::Duration::from_millis(16);
        self.frame_index += 1;
        let time = FrameTime {
            now:         self.now,
            dt:          std::time::Duration::from_millis(16),
            frame_index: self.frame_index,
            reason:      FrameReason::Input,
        };
        self.frames.frame_with_gesture_sessions(
            &mut self.tree,
            self.root,
            Constraints::tight(self.size),
            &self.theme,
            &mut self.text,
            &builtin_registry(),
            &time,
            None,
            &mut self.domains,
            WindowId::PRIMARY,
            &mut self.router,
            &mut self.fusion,
        );
    }
    fn snapshot(&self) -> Vec<String> {
        fn collect(nodes: &[SceneNode], output: &mut Vec<String>) {
            for node in nodes {
                match node {
                    SceneNode::Clip(clip) => {
                        output.push(format!("clip {:?}", clip.rect));
                        collect(&clip.children, output);
                    }
                    SceneNode::RetainedFragment(fragment) => collect(&fragment.children, output),
                    SceneNode::Rect(face) => output.push(format!("rect {:?}", (face.rect, face.color, face.z_index))),
                    SceneNode::RoundedRect(face) => output.push(format!("face {:?}", (face.rect, face.color, face.radius, face.z_index))),
                    SceneNode::BorderRect(edge) => {
                        output.push(format!("edge {:?}", (edge.rect, edge.border_color, edge.border_width, edge.radius, edge.z_index)))
                    }
                    SceneNode::Text(text) => output.push(format!("caption {:?}", (&text.text, text.position, text.font_size, text.color, &text.binding))),
                    SceneNode::Path(path) => output.push(format!("path {:?}", (&path.path, path.color, path.is_stroke, path.z_index))),
                    other => output.push(format!("other {other:?}")),
                }
            }
        }
        let owner = self.tree.widget_id_for_node(self.node).unwrap();
        let mut output = Vec::new();
        collect(&self.frames.local_fragment(owner).unwrap(), &mut output);
        output
    }
    fn route(&mut self, event: FusedInputEvent) {
        self.router.route_input_event(
            &mut self.tree,
            event,
            Some(self.root),
            &mut self.text,
            Some(self.frames.animation_context()),
            self.domains.primary_state_mut(),
            &mut self.bindings,
        );
    }
}

#[test]
fn dropdown_menu_stock_panels_share_outline_and_clipped_root_shadow() {
    fn inspect(nodes: &[SceneNode], clip: Option<RectF>, edges: &mut Vec<(RectF, crate::core::scene::Color, f32)>, shadows: &mut Vec<RectF>) {
        for node in nodes {
            match node {
                SceneNode::Clip(c) => inspect(&c.children, Some(clip.map_or(c.rect, |old| old.intersection(&c.rect).unwrap_or(RectF::zero()))), edges, shadows),
                SceneNode::RetainedFragment(f) => inspect(&f.children, clip, edges, shadows),
                SceneNode::Layer(l) => inspect(&l.children, clip, edges, shadows),
                SceneNode::Scroll(s) => inspect(&s.children, clip, edges, shadows),
                SceneNode::BorderRect(b) => edges.push((b.rect, b.border_color, b.border_width)),
                SceneNode::Shadow(_) => shadows.push(clip.expect("detached shadow must have its admitted clip")),
                _ => {}
            }
        }
    }
    for theme in [Theme::dark(), Theme::light()] {
        for scale in [1.0, 1.5, 2.0] {
            for command in [false, true] {
                let mut f = Fixture::new(command, theme.clone(), 173.5, scale, true);
                let pos = f.tree.get_absolute_paint_rect(f.node).unwrap().center();
                for down in [true, false] {
                    f.now += std::time::Duration::from_millis(30);
                    f.route(if down {
                        FusedInputEvent::PointerDown {
                            window_id: WindowId::PRIMARY,
                            time: f.now,
                            pos,
                            device: PointerDevice::Mouse,
                            button: PointerButton::Primary,
                            click_count: 1,
                        }
                    } else {
                        FusedInputEvent::PointerUp {
                            window_id: WindowId::PRIMARY,
                            time: f.now,
                            pos,
                            device: PointerDevice::Mouse,
                            button: PointerButton::Primary,
                        }
                    });
                }
                f.interaction_frame();
                f.interaction_frame();
                f.interaction_frame();
                // The gesture harness advances presentation at its fixed 1x.
                // The next ordinary paint uses this fixture's actual scale.
                f.frame();
                let owner = f.tree.widget_id_for_node(f.node).unwrap();
                let overlay = f.frames.overlay_fragment(owner).unwrap();
                let (mut edges, mut shadows) = (Vec::new(), Vec::new());
                inspect(&overlay, None, &mut edges, &mut shadows);
                assert_eq!(edges.len(), 1, "one real popup outline: {command}, {scale}, {edges:?}");
                assert_eq!((edges[0].1, edges[0].2), (theme.menu_edge().into(), 1.0));
                assert_eq!(shadows.len(), 1);
                let trigger = f.tree.get_absolute_paint_rect(f.node).unwrap();
                let expected_bottom = if command { trigger.bottom() } else { (trigger.bottom() * scale).round() / scale };
                assert_eq!(shadows[0].y, expected_bottom, "{command}, {scale}: {shadows:?}, {trigger:?}");
            }
            let rows = [ChoiceMenuRow::Item {
                id:       crate::model::selection_resolver::OptionId::from_raw(71),
                label:    "Inspect stock",
                trailing: None,
            }];
            let item = MenuItem::ActionRow {
                id:       503,
                label:    "Inspect stock".into(),
                icon:     None,
                shortcut: None,
                disabled: false,
                submenu:  None,
            };
            for widget in [
                Box::new(ChoiceList::new(&rows).unwrap()) as Box<dyn Widget>,
                Box::new(MenuList::new(&[item]).unwrap()),
            ] {
                let f = Fixture::from_widget(widget, theme.clone(), 173.5, scale, 30.0);
                let owner = f.tree.widget_id_for_node(f.node).unwrap();
                let (mut edges, mut shadows) = (Vec::new(), Vec::new());
                inspect(&f.frames.local_fragment(owner).unwrap(), None, &mut edges, &mut shadows);
                assert_eq!(edges.len(), 1);
                assert_eq!((edges[0].1, edges[0].2), (theme.menu_edge().into(), 1.0));
                assert!(shadows.is_empty());
            }
        }
    }
}

#[test]
fn dropdown_menu_stock_text_pair_shares_real_faces_captions_and_fine_disclosure() {
    for theme in [Theme::dark(), Theme::light()] {
        for scale in [1.0, 1.5, 2.0] {
            for width in [18.5, 86.25, 173.5, 230.0] {
                for enabled in [false, true] {
                    let mut command = Fixture::new(true, theme.clone(), width, scale, enabled);
                    let mut choice = Fixture::new(false, theme.clone(), width, scale, enabled);
                    let rect = command.tree.get_absolute_paint_rect(command.node).unwrap();
                    assert_eq!(rect, choice.tree.get_absolute_paint_rect(choice.node).unwrap());
                    assert_eq!((rect.x, rect.y), (7.25, 8.5));
                    assert_eq!(command.snapshot(), choice.snapshot(), "settled real pair: {scale}, {width}, {enabled}");
                    assert!(command.snapshot().iter().any(|entry| entry.starts_with("path ")));
                    for f in [&mut command, &mut choice] {
                        let pos = rect.center();
                        f.route(FusedInputEvent::PointerMove {
                            window_id: WindowId::PRIMARY,
                            time: web_time::Instant::now(),
                            pos,
                            delta: (0.0, 0.0),
                            device: PointerDevice::Mouse,
                            buttons: PointerButtonsState::default(),
                        });
                        let owner = f.tree.widget_id_for_node(f.node).unwrap();
                        f.router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
                        f.frame();
                    }
                    assert_eq!(command.snapshot(), choice.snapshot(), "actual hover/focus pair");
                }
            }
        }
    }
}
