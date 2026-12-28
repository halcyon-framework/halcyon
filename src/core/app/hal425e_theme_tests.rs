use super::*;
use crate::{
    core::{
        composition::{flex, mount, widget},
        layout::{Alignment, Padding},
        paint::Color,
        widget::{Widget, WidgetDowncast},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    utils::id::WidgetInternalId,
    widgets::{fixed_spacer::FixedSpacer, flex::Flex, label::Label},
};

#[path = "../../../examples/availability_support/managed_action.rs"]
mod managed_action;
use managed_action::{ControlSkin, ManagedActionAppearance, ManagedActionControl};

struct Mounted {
    app:       AppContext,
    published: Theme,
    tree:      WidgetTree,
    root:      NodeId,
    label:     crate::core::widget_tree::WidgetHandle<Label>,
    custom:    crate::core::widget_tree::WidgetHandle<ManagedActionControl>,
    retained:  RetainedSceneTestHarness,
    text:      FontManagerTextEngine,
    domains:   InteractionDomains,
}
impl Mounted {
    fn new() -> Self {
        Self::with_label(Label::new("Theme dependent text"))
    }

    fn with_label(label: Label) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let (label, _, custom) = mount(
            &mut tree,
            root,
            flex(
                Flex::column().with_align_items(Alignment::Start),
                (widget(label).capture(), widget(FixedSpacer::vertical(8.0)).capture(), widget(ManagedActionControl::new(true)).capture()),
            ),
        )
        .unwrap();
        let mut f = Self {
            app: AppContext::new(Theme::light()),
            published: Theme::light(),
            tree,
            root,
            label,
            custom,
            retained: RetainedSceneTestHarness::new(),
            text: FontManagerTextEngine::new(),
            domains: InteractionDomains::new(),
        };
        f.frame();
        f.frame();
        f
    }
    fn publish(&mut self) -> bool {
        self.app.publish_pending_theme(&mut self.published, &mut self.tree, self.root)
    }
    fn frame(&mut self) -> RetainedSceneTestFrame {
        test_begin_frame_layout_tracking();
        self.retained.frame_with_appearance(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(500.0, 250.0)),
            &self.published,
            &mut self.text,
            &crate::core::icons::builtin_registry(),
            &self.domains,
            WindowId::PRIMARY,
        )
    }
    fn epochs(&self) -> Vec<(NodeId, u64)> {
        let mut nodes = vec![self.root];
        let mut result = Vec::new();
        while let Some(id) = nodes.pop() {
            result.push((id, self.tree.node(id).unwrap().layout_epoch));
            nodes.extend(self.tree.children(id));
        }
        result
    }
}

#[test]
fn hal425e_graphite_replacement_keeps_mounted_value_and_returns_to_idle() {
    let mut f = Mounted::new();
    let node = f.tree.resolve_widget(&f.label).unwrap();
    let owner = f.tree.widget_id_for_node(node).unwrap();
    assert!(f.tree.set_label_text(&f.label, "Edited value").unwrap());
    assert!(f.frame().scene_built);
    for theme in [Theme::default(), Theme::light(), Theme::dark()] {
        f.app.set_theme(theme.clone());
        assert!(f.publish());
        assert!(f.frame().scene_built);
        assert_eq!(f.published, theme);
        assert_eq!(f.tree.resolve_widget(&f.label).unwrap(), node);
        assert_eq!(f.tree.widget_id_for_node(node), Some(owner));
        assert!(f.tree.read_widget(&f.label, |label| label.text == "Edited value").unwrap());
        let fragment = f.retained.local_fragment(owner).unwrap();
        f.app.set_theme(theme);
        assert!(!f.publish());
        assert!(!f.frame().scene_built);
        assert!(Arc::ptr_eq(&fragment, &f.retained.local_fragment(owner).unwrap()));
    }
}

#[test]
fn hal425e_label_foreground_follows_publication_without_relayout() {
    use crate::widgets::label::LabelColorRole;

    let literal = Color::from_hex(0x9358c3);
    for role in [LabelColorRole::Primary, LabelColorRole::Secondary, LabelColorRole::Muted] {
        let label = || Label::new("Caption");
        for (label, overridden) in [
            (label().with_color_role(role), false),
            (label().with_color(literal).with_color_role(role), true),
            (label().with_color_role(role).with_color(literal), true),
        ] {
            let mut f = Mounted::with_label(label);
            let node = f.tree.resolve_widget(&f.label).unwrap();
            let owner = f.tree.widget_id_for_node(node).unwrap();
            let bounds = f.tree.get_rect(node);
            let epoch = f.tree.node(node).unwrap().layout_epoch;
            for theme in [Theme::dark(), Theme::light()] {
                let ink = &theme.colors.typography;
                let expected = match role {
                    _ if overridden => literal,
                    LabelColorRole::Primary => ink.primary,
                    LabelColorRole::Secondary => ink.secondary,
                    LabelColorRole::Muted => ink.muted,
                };
                f.app.set_theme(theme);
                assert!(f.publish());
                assert!(!f.tree.node(node).unwrap().dirty_layout);
                assert!(f.frame().scene_built);
                assert_eq!(f.tree.resolve_widget(&f.label), Ok(node));
                assert_eq!(f.tree.get_rect(node), bounds);
                assert_eq!(f.tree.node(node).unwrap().layout_epoch, epoch);
                let fragment = f.retained.local_fragment(owner).unwrap();
                assert!(
                    fragment
                        .iter()
                        .any(|item| matches!(item, SceneNode::Text(t) if t.text == "Caption" && t.color == expected.into()))
                );
                assert!(!f.frame().scene_built);
                assert!(Arc::ptr_eq(&fragment, &f.retained.local_fragment(owner).unwrap()));
            }
        }
    }
}

#[test]
fn hal425e_equal_and_round_trip_selection_preserve_all_retained_work() {
    let mut f = Mounted::new();
    let epochs = f.epochs();
    let owner = f.tree.widget_id_for_node(f.tree.resolve_widget(&f.custom).unwrap()).unwrap();
    let fragment = f.retained.local_fragment(owner).unwrap();
    f.app.set_theme(f.published.clone());
    assert!(!f.publish());
    let mut other = f.published.clone();
    other.geometry.root_inset += 4.0;
    f.app.set_theme(other);
    f.app.set_theme(f.published.clone());
    assert!(!f.publish());
    assert!(!f.app.theme_changed);
    assert!(!f.tree.node(f.root).unwrap().dirty_composition);
    assert!(!f.frame().scene_built);
    assert_eq!(f.epochs(), epochs);
    assert!(Arc::ptr_eq(&fragment, &f.retained.local_fragment(owner).unwrap()));
    assert!(!f.publish(), "idle checks do not compare or traverse Theme dependencies");
    // Authoring the currently selected value is not publication. Explicitly
    // submitting that copy must still compare against the last published value.
    f.app.theme.colors.typography.primary = Color::from_hex(0x592B71);
    assert!(!f.publish(), "there is no idle full-theme polling");
    f.app.set_theme(f.app.theme.clone());
    assert!(f.publish());
    assert_eq!(f.published.colors.typography.primary, Color::from_hex(0x592B71));
}

#[test]
fn hal425e_complete_theme_values_and_system_policy_are_independent() {
    let changes: &[fn(&mut Theme)] = &[
        |t| t.set_density(crate::core::theme::DensityMode::Compact),
        |t| t.button_material_policy = crate::core::appearance::ButtonMaterialPolicy::SdfV3,
        |t| t.geometry.button.padding_x += 1.0,
        |t| t.typography.selection_alpha += 0.1,
        |t| t.colors.plot.background = Color::from_hex(0x112233),
        |t| t.interaction.hover_delay_ms += 1,
        |t| t.styles.hover.max_alpha += 0.1,
        |t| t.spacing.s += 1.0,
        |t| t.padding.m += 1.0,
        |t| t.borders.b1 += 1.0,
        |t| t.radii.m += 1.0,
        |t| t.scrollbar_geom.hit_expansion += 1.0,
        |t| t.list_geom.row_height += 1.0,
        |t| t.shadows.elevation[2].far_alpha += 0.1,
        |t| t.focus_ring.alpha += 0.1,
        |t| t.tooltip.gap += 1.0,
    ];
    let mut f = Mounted::new();
    for change in changes {
        let mut next = f.published.clone();
        change(&mut next);
        assert_ne!(next, f.published);
        f.app.set_theme(next.clone());
        assert!(f.publish());
        assert_eq!(f.published, next);
        f.frame();
    }
    let same = f.published.clone();
    f.app.follow_system_theme(same.clone(), same.clone());
    assert!(f.app.is_system_theme());
    assert!(!f.publish());
    assert_eq!(f.app.system_color_scheme(), None);
    assert!(!f.app.observe_system_color_scheme(SystemColorScheme::Dark));
    assert!(!f.app.observe_system_color_scheme(SystemColorScheme::Light));
    let mut authored_dark = same.clone();
    authored_dark.colors.typography.primary = Color::from_hex(0x481C73);
    f.app.follow_system_theme(same.clone(), authored_dark.clone());
    assert!(!f.publish(), "changing only the unselected authored slot has no visual effect");
    assert!(!f.tree.node(f.root).unwrap().dirty_composition);
    assert!(f.app.observe_system_color_scheme(SystemColorScheme::Dark));
    assert!(f.publish());
    assert_eq!(f.published, authored_dark);
    assert!(!f.app.observe_system_color_scheme(SystemColorScheme::Dark));
    assert!(f.app.observe_system_color_scheme(SystemColorScheme::Light));
    assert!(f.publish());
    assert_eq!(f.published, same);
    f.app.set_theme(same);
    assert!(!f.app.is_system_theme());
    assert!(!f.publish());
    assert!(!f.app.observe_system_color_scheme(SystemColorScheme::Dark));
}

#[test]
fn hal425e_qualified_color_paint_and_real_metrics_use_existing_layout_owner() {
    let mut f = Mounted::new();
    let epochs = f.epochs();
    let custom_node = f.tree.resolve_widget(&f.custom).unwrap();
    let label_node = f.tree.resolve_widget(&f.label).unwrap();
    let allocation = f.tree.get_rect(custom_node).unwrap();
    let mut next = f.published.clone();
    next.colors.typography.primary = Color::from_hex(0xAB3921);
    let appearance = ManagedActionAppearance::from_theme(&next, ControlSkin::Outline, Padding::symmetric(12.0, 10.0), 40).unwrap();
    f.tree.update_widget(&f.custom, |widget, _| widget.set_appearance(appearance)).unwrap().unwrap();
    f.app.set_theme(next);
    assert!(f.publish());
    for (node, _) in &epochs {
        assert!(!f.tree.node(*node).unwrap().dirty_layout);
    }
    let frame = f.frame();
    assert!(frame.scene_built && frame.visual_changed);
    assert_eq!(f.epochs(), epochs, "no owner remeasured on the qualified geometry path");
    assert_eq!(f.tree.get_rect(custom_node).unwrap(), allocation);
    assert_eq!(
        f.tree
            .read_widget(&f.custom, |widget| widget.appearance_snapshot().unwrap().body().content_color())
            .unwrap(),
        Color::from_hex(0xAB3921)
    );
    fn has_text(nodes: &[SceneNode], color: Color) -> bool {
        nodes.iter().any(|node| match node {
            SceneNode::Text(value) => value.text == "Theme dependent text" && value.color == color.into(),
            SceneNode::Clip(value) => has_text(&value.children, color),
            SceneNode::Layer(value) => has_text(&value.children, color),
            SceneNode::RetainedFragment(value) => has_text(&value.children, color),
            _ => false,
        })
    }
    assert!(has_text(&frame.scene_root, Color::from_hex(0xAB3921)));
    let label_before = f.tree.get_rect(label_node).unwrap();
    let mut larger = f.published.clone();
    larger.typography.font_size *= 1.5;
    f.app.set_theme(larger);
    assert!(f.publish());
    assert!(f.tree.node(label_node).unwrap().dirty_layout);
    assert!(f.tree.node(f.root).unwrap().dirty_layout, "child requirements propagate through qualified ancestors");
    f.frame();
    assert!(f.tree.get_rect(label_node).unwrap().height > label_before.height);
    assert!(f.tree.node(custom_node).unwrap().layout_epoch > epochs.iter().find(|(node, _)| *node == custom_node).unwrap().1);
    f.tree.mark_layout_dirty(label_node);
    let mut paint = f.published.clone();
    paint.colors.typography.muted = Color::from_hex(0x143948);
    f.app.set_theme(paint);
    f.publish();
    assert!(f.tree.node(label_node).unwrap().dirty_layout, "the declaration cannot clear unrelated dirty work");
    f.frame();
}

struct UnqualifiedColorLayout {
    id:       WidgetInternalId,
    measures: Rc<Cell<u32>>,
}
impl WidgetDowncast for UnqualifiedColorLayout {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl Widget for UnqualifiedColorLayout {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> crate::core::layout::LayoutResult {
        self.measures.set(self.measures.get() + 1);
        crate::core::layout::LayoutResult::fit(
            constraints.constrain(Size::new(if cx.theme.colors.typography.primary == Color::from_hex(0x123456) { 180.0 } else { 60.0 }, 24.0)),
        )
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
}

#[test]
fn hal425e_unqualified_color_layout_and_adaptive_clearance_remain_conservative() {
    let mut f = Mounted::new();
    let parent = f.tree.parent(f.tree.resolve_widget(&f.label).unwrap()).unwrap();
    let measures = Rc::new(Cell::new(0));
    let node = f.tree.add_child(
        parent,
        Box::new(UnqualifiedColorLayout {
            id:       WidgetInternalId::new(),
            measures: measures.clone(),
        }),
        None,
        0,
    );
    let clearance = f.tree.add_child(parent, Box::new(Flex::row().with_scrollbar_content_clearance()), None, 0);
    f.frame();
    let before = measures.get();
    let old_width = f.tree.get_rect(node).unwrap().width;
    let mut theme = f.published.clone();
    theme.colors.typography.primary = Color::from_hex(0x123456);
    theme.scrollbar_geom.thickness += 12.0;
    f.app.set_theme(theme);
    f.publish();
    assert!(f.tree.node(node).unwrap().dirty_layout && f.tree.node(clearance).unwrap().dirty_layout);
    f.frame();
    assert!(measures.get() > before);
    assert!(f.tree.get_rect(node).unwrap().width > old_width);
    assert_eq!(f.tree.get_rect(clearance).unwrap().width, 2.0 * (f.published.scrollbar_geom.thickness + f.published.scrollbar_geom.hit_expansion));
}

#[test]
fn hal425e_legacy_toggle_uses_publication_and_pending_work_survives_idle_admission() {
    let mut f = Mounted::new();
    crate::runtime::builtins::register_builtin_actions(&mut f.app.registry);
    let handler = f.app.registry.legacy_action(crate::runtime::actions::ActionId(1)).unwrap().handler;
    handler(&mut f.app);
    assert!(f.app.theme_changed && f.app.theme.is_dark());
    assert!(f.publish());
    assert!(f.published.is_dark());
    let start = Instant::now();
    let mut ticker = EngineTicker::new(start);
    for elapsed in [0, 34, 68] {
        let frame = ticker.begin_frame_at(start + Duration::from_millis(elapsed));
        ticker.mark_rendered(frame.now);
    }
    let now = start + Duration::from_millis(69);
    assert!(ticker.should_throttle(now));
    f.app.set_theme(f.published.clone());
    if f.app.theme_changed {
        ticker.notify_reason(FrameReason::Forced);
    }
    assert!(!ticker.should_throttle(now));
    assert!(!f.publish());
    for source in [include_str!("run.rs"), include_str!("ui_loop.rs")] {
        assert!(source.contains("publish_pending_theme(&mut theme, &mut widget_tree"));
        let gate = source
            .find("if should_throttle_native_frame(")
            .or_else(|| source.rfind("if ticker.should_throttle(frame_time.now)"))
            .unwrap();
        assert!(source[..gate].rfind("app_root.context.theme_changed").is_some());
    }
}
