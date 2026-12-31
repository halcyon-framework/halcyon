use super::*;
use crate::{
    core::{
        app::{RetainedSceneTestHarness, settle_test_widget_availability},
        event::{FusedInputEvent, InteractionDomains, KeyCode, Modifiers, PhysicalKeyCode, PointerButton, PointerButtonsState, PointerDevice, WindowId},
        event_router::EventRouter,
        icons::builtin_registry,
        input_fusion::InputFusion,
        layout::{Alignment, EdgeInsets, FlexParams},
        math::Point,
        scene::SceneNode,
        widget_tree::WidgetTree,
    },
    model::{
        default_selection_resolver::DefaultSelectionResolver,
        selection_resolver::{OptionId, ResolverHandle},
        tab_bar::tab_bar_sink,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::{
        button::{Button, ButtonPresentation},
        checkbox::Checkbox,
        combo_box::ComboBox,
        flex::Flex,
        list::{List, ListItem},
        radio_group::RadioId,
        radio_group_widget::{RadioGroup, RadioGroupId},
        section_surfaces::DisclosureSectionHeader,
        segmented_control::{Segment, SegmentedControl},
        slider::Slider,
        spin_box::SpinBox,
        switch::Switch,
        tab_bar::{TabBar, TabEntries, TabEntry, TabId},
        tabular_view::row::RowId,
        text_field::TextField,
    },
};
use std::time::Instant;

struct Fixture {
    tree:    WidgetTree,
    root:    NodeId,
    node:    NodeId,
    router:  EventRouter,
    domains: InteractionDomains,
    frames:  RetainedSceneTestHarness,
    text:    FontManagerTextEngine,
    theme:   Theme,
    time:    f64,
    width:   f32,
}
impl Fixture {
    fn new(widget: Box<dyn Widget>, theme: Theme, width: f32) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_padding(EdgeInsets::all(11.25)).with_align_items(Alignment::Stretch)), None, 0);
        let node = tree.add_child(root, widget, None, 0);
        tree.set_flex(node, FlexParams::fixed(28.0));
        let mut result = Self {
            tree,
            root,
            node,
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            frames: RetainedSceneTestHarness::new_at_scale(2.0),
            text: FontManagerTextEngine::new(),
            theme,
            time: 0.0,
            width,
        };
        result.frame();
        result
    }
    fn frame(&mut self) -> crate::core::app::RetainedSceneTestFrame {
        self.time += 0.25;
        self.frames.advance_transition_time(self.time);
        self.tree
            .process_composite_choice_work(&mut self.router, self.domains.primary_state_mut(), &mut self.text, (self.time * 1000.0) as u64);
        let frame = self.frames.frame_with_appearance(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(self.width, 72.0)),
            &self.theme,
            &mut self.text,
            &builtin_registry(),
            &self.domains,
            WindowId::PRIMARY,
        );
        crate::core::app::post_layout_populate_input_projections(&mut self.tree);
        frame
    }
    fn route(&mut self, event: FusedInputEvent) {
        self.router.route_input_event(
            &mut self.tree,
            event,
            Some(self.root),
            &mut self.text,
            Some(self.frames.animation_context()),
            self.domains.primary_state_mut(),
            &mut BindingRegistry::new(),
        );
    }
    fn point(&mut self, state: PreviewState) {
        let rect = self.tree.get_absolute_paint_rect(self.node).unwrap();
        let mut pos = rect.center();
        if self.tree.node(self.node).unwrap().widget().as_any().is::<SegmentedControl>() {
            pos.x = rect.x + rect.width * 0.75;
        }
        if self.tree.node(self.node).unwrap().widget().as_any().is::<SpinBox>() {
            pos = Point::new(rect.right() - 6.0, rect.y + rect.height * 0.25);
        }
        if self.tree.node(self.node).unwrap().widget().as_any().is::<RadioGroup>() {
            pos.x = rect.x + self.theme.geometry.checkbox.size * 0.5;
        }
        if self.tree.node(self.node).unwrap().widget().as_any().is::<Checkbox>() {
            pos.x = rect.x + self.theme.geometry.checkbox.size * 0.5;
        }
        if self.tree.node(self.node).unwrap().widget().as_any().is::<TabBar>() {
            pos.x = rect.x + self.theme.geometry.checkbox.size;
        }
        self.route(FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos,
            delta: (0.0, 0.0),
            device: PointerDevice::Mouse,
            buttons: PointerButtonsState::default(),
        });
        self.frame();
        if state == PreviewState::Pressed {
            self.route(FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            });
        }
    }
    fn state(&mut self, state: PreviewState) {
        match state {
            PreviewState::Rest => {}
            PreviewState::Hover | PreviewState::Pressed => self.point(state),
            PreviewState::Focus => {
                let owner = self.tree.widget_id_for_node(self.node).unwrap();
                self.router.request_focus_for_widget(&mut self.tree, owner, self.domains.primary_state_mut());
                if self.tree.node(self.node).unwrap().widget().as_any().is::<List>() {
                    self.route(FusedInputEvent::KeyDown {
                        window_id:    WindowId::PRIMARY,
                        time:         Instant::now(),
                        key_code:     KeyCode::Down,
                        physical_key: PhysicalKeyCode::Unknown,
                        reservation:  None,
                        modifiers:    Modifiers::default(),
                        repeat:       false,
                    });
                }
            }
            PreviewState::Disabled => {
                let widget = self.tree.node(self.node).unwrap().widget().as_any();
                // These owners accept availability in their declaration; a header
                // has no disabled appearance. Other controls use the live lane.
                if !widget.is::<RadioGroup>()
                    && !widget.is::<TabBar>()
                    && !widget.is::<List>()
                    && !widget.is::<Checkbox>()
                    && !widget.is::<Switch>()
                    && !widget.is::<SegmentedControl>()
                    && !widget.is::<DisclosureSectionHeader>()
                {
                    self.tree
                        .request_widget_enabled(self.node, false)
                        .expect("ordinary live availability participant");
                    settle_test_widget_availability(
                        &mut self.tree,
                        &mut self.router,
                        &mut InputFusion::new(),
                        self.domains.primary_state_mut(),
                        &mut BindingRegistry::new(),
                        &mut self.text,
                    );
                }
            }
        }
        self.frame();
        self.frame();
    }
    fn signature(&self) -> Vec<String> {
        fn collect(fixture: &Fixture, node: NodeId, out: &mut Vec<SceneNode>) {
            let rect = fixture.tree.get_absolute_paint_rect(node).unwrap();
            if rect.width <= 0.0 || rect.height <= 0.0 {
                return;
            }
            let owner = fixture.tree.widget_id_for_node(node).unwrap();
            if let Some(fragment) = fixture.frames.local_fragment(owner) {
                out.extend(fragment.iter().cloned());
            }
            for child in fixture.tree.children(node) {
                collect(fixture, child, out);
            }
        }
        // Include the real composite editor's ordinary child content, while
        // keeping popup overlays outside this closed-control comparison.
        let mut fragment = Vec::new();
        collect(self, self.node, &mut fragment);
        let bounds = self.tree.get_absolute_paint_rect(self.node).unwrap();
        let mut result = signature(&fragment, bounds);
        if self.tree.node(self.node).unwrap().widget().as_any().is::<SpinBox>()
            || self
                .tree
                .node(self.node)
                .unwrap()
                .widget()
                .as_any()
                .downcast_ref::<ControlPreview>()
                .is_some_and(|preview| matches!(preview.content(), PreviewContent::SpinBox(_)))
        {
            // Host and delegated editor may emit the disjoint value/unit runs in
            // either order. Compare both complete run records, including clips.
            let slots: Vec<_> = result
                .iter()
                .enumerate()
                .filter_map(|(index, record)| record.contains("/Text(").then_some(index))
                .collect();
            let mut runs: Vec<_> = slots.iter().map(|&index| result[index].clone()).collect();
            runs.sort();
            for (slot, run) in slots.into_iter().zip(runs) {
                result[slot] = run;
            }
        }
        result
    }
}

/// Ignore only owner keys and equivalent rectangular clip nesting. All leaf
/// geometry, inks, font bindings, glyphs, layers and rounded clips remain compared.
fn signature(nodes: &[SceneNode], bounds: RectF) -> Vec<String> {
    fn visit(nodes: &[SceneNode], clip: Option<RectF>, rounded: &[(RectF, crate::core::scene::RoundedCorners)], out: &mut Vec<String>) {
        for node in nodes {
            match node {
                SceneNode::RetainedFragment(fragment) => visit(&fragment.children, clip, rounded, out),
                SceneNode::Clip(group) => {
                    let clipped = clip.map_or(Some(group.rect), |previous| previous.intersection(&group.rect));
                    let mut rounds = rounded.to_vec();
                    if let Some(corners) = group.rounded {
                        rounds.push((group.rect, corners));
                    }
                    visit(&group.children, clipped, &rounds, out);
                }
                SceneNode::Layer(group) => visit(&group.children, clip, rounded, out),
                SceneNode::Text(run) => {
                    let face = run.binding.as_ref().map(|binding| binding.face().font_id());
                    out.push(format!(
                        "{clip:?}/{rounded:?}/Text({:?}, {:?}, {}, {:?}, {}, {:?}, {:?})",
                        run.text, run.position, run.font_size, run.color, run.z_index, run.backgrounds, face
                    ));
                }
                _ => {
                    let mut node = node.clone();
                    match &mut node {
                        SceneNode::Rect(n) => n.key = None,
                        SceneNode::BorderRect(n) => n.key = None,
                        SceneNode::BorderRectCorners(n) => n.key = None,
                        SceneNode::RoundedRect(n) => n.key = None,
                        SceneNode::RoundedRectCorners(n) => n.key = None,
                        SceneNode::Text(n) => n.key = None,
                        SceneNode::Image(n) => n.key = None,
                        SceneNode::Circle(n) => n.key = None,
                        SceneNode::Ellipse(n) => n.key = None,
                        SceneNode::Line(n) => n.key = None,
                        SceneNode::Polyline(n) => n.key = None,
                        SceneNode::LuminousContour(_) => {}
                        SceneNode::Path(n) => n.key = None,
                        SceneNode::Shadow(n) => n.key = None,
                        SceneNode::GradientRect(n) => n.key = None,
                        other => panic!("unexpected stock primitive: {other:?}"),
                    }
                    out.push(format!("{clip:?}/{rounded:?}/{node:?}"));
                }
            }
        }
    }
    let mut result = Vec::new();
    let _ = bounds;
    visit(nodes, None, &[], &mut result);
    result
}

fn pair(index: usize, state: PreviewState) -> (Box<dyn Widget>, PreviewContent, &'static str) {
    match index {
        0 => (Box::new(Button::with_text("Publish")), PreviewContent::Button(ButtonPreview::new("Publish")), "Publish"),
        1 => {
            let live = Button::with_text("Refresh")
                .try_with_icon(crate::core::icon::IconId::REFRESH, crate::core::icon::IconSize::M)
                .unwrap()
                .try_with_presentation(ButtonPresentation::Icon)
                .unwrap();
            let mut view = ButtonPreview::new("Refresh");
            view.icon = Some((crate::core::icon::IconId::REFRESH, crate::core::icon::IconSize::M));
            view.presentation = ButtonPresentation::Icon;
            (Box::new(live), PreviewContent::Button(view), "")
        }
        2 => {
            let mut live = Checkbox::new().with_label("Notify");
            live.set_checked(true);
            live.set_disabled(state == PreviewState::Disabled);
            (Box::new(live), PreviewContent::Checkbox(BinaryPreview::new(true, Some("Notify".into()))), "Notify")
        }
        3 => {
            let mut live = RadioGroup::with_labeled_options(RadioGroupId(41), &[(RadioId(4), "Remote")]).with_horizontal_layout();
            live.set_selected(Some(RadioId(4)));
            live.set_disabled(state == PreviewState::Disabled);
            (Box::new(live), PreviewContent::Radio(BinaryPreview::new(true, Some("Remote".into()))), "Remote")
        }
        4 => {
            let mut live = Switch::on(true).with_label("Sync");
            live.set_disabled(state == PreviewState::Disabled);
            (Box::new(live), PreviewContent::Switch(BinaryPreview::new(true, Some("Sync".into()))), "Sync")
        }
        5 => (Box::new(TextField::new().with_text("A different value")), PreviewContent::Text(TextPreview::new("A different value")), "A different value"),
        6 => {
            let live = TextField::new().with_text("Find valve").with_leading_icon(crate::core::icon::IconId::SEARCH);
            let mut view = TextPreview::new("Find valve");
            view.leading_icon = Some(crate::core::icon::IconId::SEARCH);
            (Box::new(live), PreviewContent::Text(view), "Find valve")
        }
        7 => {
            let live = SpinBox::new().with_min(-100).with_max(9000).with_value(370).with_unit("Hz");
            let mut view = SpinBoxPreview::new(370);
            view.min = Some(-100);
            view.max = Some(9000);
            view.unit = Some("Hz".into());
            view.active_part = Some(SpinPart::Increment);
            (Box::new(live), PreviewContent::SpinBox(view), "370")
        }
        8 => {
            let mut live = ComboBox::new(ResolverHandle::new(DefaultSelectionResolver::strict()));
            live.set_options(&[(OptionId::from_raw(71), "Standby"), (OptionId::from_raw(390), "Running")]);
            live.set_text_input_enabled(false);
            live.set_display_selection(Some(OptionId::from_raw(390)), "Running".into()).unwrap();
            (
                Box::new(live),
                PreviewContent::Selector(SelectorPreview::new(
                    vec![(OptionId::from_raw(71), "Standby".into()), (OptionId::from_raw(390), "Running".into())],
                    Some(OptionId::from_raw(390)),
                )),
                "Running",
            )
        }
        9 => (Box::new(Slider::new(0.0, 100.0).with_value(37.0)), PreviewContent::Slider(SliderPreview::new(0.37)), ""),
        10 => {
            let parts = vec![
                Segment::new("One").with_enabled(state != PreviewState::Disabled),
                Segment::new("Two").with_enabled(state != PreviewState::Disabled),
            ];
            let live = SegmentedControl::new(parts.clone(), 1).with_equal_width(true).with_fill_width(true);
            let mut view = SegmentedPreview::new(parts, 1);
            view.active_part = Some(1);
            view.equal_width = true;
            view.fill_width = true;
            (Box::new(live), PreviewContent::Segments(view), "Two")
        }
        11 => {
            let entries = vec![TabEntry::new(TabId(3), "Overview"), TabEntry::new(TabId(8), "History")];
            let mut live = TabBar::new(tab_bar_sink());
            live.set_entries(TabEntries::try_new(entries.clone()).unwrap());
            live.set_active_tab(Some(TabId(3)));
            live.set_disabled(state == PreviewState::Disabled);
            let mut view = TabsPreview::new(TabEntries::try_new(entries).unwrap(), Some(TabId(3)));
            view.active_part = Some(TabId(3));
            (Box::new(live), PreviewContent::Tabs(view), "Overview")
        }
        12 => {
            let item = ListItem::new(RowId::from_raw(940), "Independent subject");
            let mut live = List::new(crate::core::ordered_selection::SelectionMode::Single);
            live.set_item_height(28.0);
            live.set_items(vec![item.clone()]).unwrap();
            live.set_disabled(state == PreviewState::Disabled);
            (Box::new(live), PreviewContent::ListRow(ListRowPreview::new(item, 28.0)), "Independent subject")
        }
        _ => {
            let live = DisclosureSectionHeader::new("Settings", true).with_inline_presentation();
            let mut view = SectionPreview::new("Settings", true);
            view.inline = true;
            (Box::new(live), PreviewContent::Section(view), "SETTINGS")
        }
    }
}

#[test]
fn control_preview_actual_owners_share_stock_faces_content_and_geometry() {
    let mut failures = Vec::new();
    for theme in [Theme::dark(), Theme::light()] {
        for width in [101.5, 283.0] {
            for index in 0..14 {
                for state in [
                    PreviewState::Rest,
                    PreviewState::Hover,
                    PreviewState::Focus,
                    PreviewState::Pressed,
                    PreviewState::Disabled,
                ] {
                    let (widget, mut content, caption) = pair(index, state);
                    let mut live = Fixture::new(widget, theme.clone(), width);
                    // Hovering a segmented/tab part and pressing a spinner use their
                    // actual measured part, rather than a catalogue-wide coordinate.
                    live.state(state);
                    match &mut content {
                        PreviewContent::SpinBox(value) => {
                            value.value = live.tree.node(live.node).unwrap().widget().as_any().downcast_ref::<SpinBox>().unwrap().value();
                            if state == PreviewState::Pressed {
                                value.selection = Some(0..value.value.to_string().len());
                            }
                        }
                        PreviewContent::Slider(value) => {
                            value.position = live.tree.node(live.node).unwrap().widget().as_any().downcast_ref::<Slider>().unwrap().value() / 100.0
                        }
                        PreviewContent::ListRow(value) => {
                            value.selected = live
                                .tree
                                .node(live.node)
                                .unwrap()
                                .widget()
                                .as_any()
                                .downcast_ref::<List>()
                                .unwrap()
                                .is_selected(0)
                        }
                        PreviewContent::Checkbox(value) => {
                            value.value = live
                                .tree
                                .node(live.node)
                                .unwrap()
                                .widget()
                                .as_any()
                                .downcast_ref::<Checkbox>()
                                .unwrap()
                                .is_checked()
                        }
                        PreviewContent::Switch(value) => {
                            value.value = live.tree.node(live.node).unwrap().widget().as_any().downcast_ref::<Switch>().unwrap().is_on()
                        }
                        _ => {}
                    }
                    let mut inert = Fixture::new(Box::new(ControlPreview::new(content, state).unwrap()), theme.clone(), width);
                    inert.frame();
                    let actual = live.signature();
                    let illustrated = inert.signature();
                    assert!(!actual.is_empty(), "actual owner {index}");
                    if !caption.is_empty() && width >= 283.0 {
                        let caption = if let PreviewContent::SpinBox(value) = inert
                            .tree
                            .node(inert.node)
                            .unwrap()
                            .widget()
                            .as_any()
                            .downcast_ref::<ControlPreview>()
                            .unwrap()
                            .content()
                        {
                            value.value.to_string()
                        } else {
                            caption.to_string()
                        };
                        assert!(actual.iter().any(|entry| entry.contains(&caption)), "actual caption {index} {state:?}: {actual:?}");
                        assert!(illustrated.iter().any(|entry| entry.contains(&caption)), "illustrated caption {index} {state:?}: {illustrated:?}");
                    }
                    if live.tree.get_rect(live.node) != inert.tree.get_rect(inert.node) {
                        failures.push(format!(
                            "allocation {index} {state:?} width={width}: {:?} / {:?}",
                            live.tree.get_rect(live.node),
                            inert.tree.get_rect(inert.node)
                        ));
                    }
                    if actual != illustrated {
                        let first = actual
                            .iter()
                            .zip(&illustrated)
                            .position(|(a, b)| a != b)
                            .unwrap_or(actual.len().min(illustrated.len()));
                        failures.push(format!(
                            "owner {index} {state:?}, width={width}, dark={} leaves {}/{} first {first}: {:?} / {:?}",
                            theme.is_dark(),
                            actual.len(),
                            illustrated.len(),
                            actual.get(first),
                            illustrated.get(first)
                        ));
                        if index == 7 {
                            failures.push(format!(
                                "value/unit: {:?} / {:?}",
                                &actual[actual.len().saturating_sub(2)..],
                                &illustrated[illustrated.len().saturating_sub(2)..]
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn control_preview_checked_updates_preserve_data_and_have_no_input_or_idle_work() {
    for density in [None, Some(DensityMode::Compact)] {
        let mut preview = ControlPreview::new(PreviewContent::Button(ButtonPreview::new("A settled illustration")), PreviewState::Rest).unwrap();
        preview.set_density(density);
        let mut settled = Fixture::new(Box::new(preview), Theme::dark(), 210.5);
        let handle = settled.tree.widget_handle::<ControlPreview>(settled.node).unwrap();
        let saved = settled
            .tree
            .read_widget(&handle, |preview| {
                let PreparedPreview::Button { visual, .. } = &preview.prepared else {
                    panic!("current Button preparation");
                };

                (preview.local_theme.as_deref().map(|theme| theme as *const Theme), visual.visual.composition.as_ptr())
            })
            .unwrap();
        assert_eq!(saved.0.is_some(), density.is_some(), "inherited previews retain no Theme");

        // Ordinary recursive Update can visit a settled widget during unrelated
        // work. Its early dirty gate must preserve every prepared allocation.
        for _ in 0..4 {
            settled
                .tree
                .update_widget(&handle, |preview, _| {
                    let mut cx = UpdateContext::with_theme(None, &settled.theme);
                    preview.update(0.016, &mut cx);
                    assert_eq!(cx.take_widget_invalidations(), (false, false, false));
                    assert!(!preview.needs_update());
                    assert_eq!(preview.local_theme.as_deref().map(|theme| theme as *const Theme), saved.0);
                    let PreparedPreview::Button { visual, .. } = &preview.prepared else {
                        panic!("settled Button preparation");
                    };
                    assert_eq!(visual.visual.composition.as_ptr(), saved.1);
                })
                .unwrap();
        }
        assert!(!settled.frame().visual_changed);
        assert!(!settled.frame().needs_next_frame);

        // An authored state change still prepares its material at ordinary
        // Update, without rebuilding the local density or requesting Layout.
        settled
            .tree
            .update_widget(&handle, |preview, _| {
                assert!(preview.set_state(PreviewState::Hover).unwrap());
                let mut cx = UpdateContext::with_theme(None, &settled.theme);
                preview.update(0.016, &mut cx);
                assert_eq!(cx.take_widget_invalidations(), (true, false, false));
                let PreparedPreview::Button { visual, .. } = &preview.prepared else {
                    panic!("updated Button preparation");
                };
                assert_eq!(visual.case, crate::core::appearance::ButtonPaintCase::Hovered);
                assert_eq!(preview.local_theme.as_deref().map(|theme| theme as *const Theme), saved.0);
            })
            .unwrap();
    }

    let content = PreviewContent::Slider(SliderPreview::new(0.37));
    let mut f = Fixture::new(Box::new(ControlPreview::new(content.clone(), PreviewState::Focus).unwrap()), Theme::dark(), 150.25);
    let owner = f.tree.widget_id_for_node(f.node).unwrap();
    let handle = f.tree.widget_handle::<ControlPreview>(f.node).unwrap();
    assert!(f.tree.children(f.node).is_empty());
    assert!(!f.tree.node(f.node).unwrap().widget().focusable());
    assert!(!f.tree.node(f.node).unwrap().widget().hit_testable());
    assert!(!f.tree.read_widget(&handle, |preview| preview.needs_update()).unwrap());
    f.tree
        .update_widget(&handle, |preview, _| {
            assert!(!preview.set_content(content.clone()).unwrap());
            assert!(!preview.set_state(PreviewState::Focus).unwrap());
            assert_eq!(preview.set_content(PreviewContent::Slider(SliderPreview::new(f32::NAN))), Err(PreviewError::InvalidValue));
            assert_eq!(preview.content(), &content);
            assert!(!preview.needs_update());
        })
        .unwrap();
    f.point(PreviewState::Pressed);
    let pos = f.tree.get_absolute_paint_rect(f.node).unwrap().center();
    f.route(FusedInputEvent::PointerUp {
        window_id: WindowId::PRIMARY,
        time: Instant::now(),
        pos,
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
    });
    f.router.request_focus_for_widget(&mut f.tree, owner, f.domains.primary_state_mut());
    assert_eq!(f.domains.primary_state().focus_manager.focused(), None);
    assert!(!f.frame().needs_next_frame);
    assert!(!f.frame().visual_changed);
    let mut light = Theme::light();
    light.typography.font_size += 1.0;
    f.tree.invalidate_theme(f.root, &f.theme, &light);
    f.theme = light;
    f.frame();
    assert_eq!(f.tree.read_widget(&handle, |preview| preview.content().clone()).unwrap(), content);
    assert!(!f.frame().needs_next_frame);
}

#[test]
fn control_preview_component_changes_retire_only_the_previous_preparation() {
    fn storage(preview: &ControlPreview) -> usize {
        match &preview.prepared {
            PreparedPreview::Text(value) => value.as_ref() as *const _ as usize,
            PreparedPreview::Tabs(value) => value.tabs.as_ptr() as usize,
            PreparedPreview::Segments(value) => value.widths.as_ptr() as usize,
            PreparedPreview::Button { visual, .. } => visual.visual.composition.as_ptr() as usize,
            _ => 0,
        }
    }

    for theme in [Theme::dark(), Theme::light()] {
        let text = PreviewContent::Text(TextPreview::new("A deliberately long retained value"));
        let mut f = Fixture::new(
            Box::new(
                ControlPreview::new(text.clone(), PreviewState::Rest)
                    .unwrap()
                    .with_density(DensityMode::Compact),
            ),
            theme.clone(),
            210.5,
        );
        let handle = f.tree.widget_handle::<ControlPreview>(f.node).unwrap();
        let mount = f.tree.concrete_mount(f.tree.widget_id_for_node(f.node).unwrap()).unwrap();

        for index in [11, 10, 7, 9, 8, 3, 13, 0, 2, 4, 12, 5] {
            let (_, mut content, _) = pair(index, PreviewState::Rest);
            if let PreviewContent::SpinBox(value) = &mut content {
                value.selection = Some(0..1);
            }
            f.tree
                .update_widget(&handle, |preview, _| {
                    assert!(preview.set_content(content.clone()).unwrap());
                    assert!(matches!(preview.prepared, PreparedPreview::None), "a changed component immediately releases the prior payload");
                    assert!(preview.layout_dirty);
                })
                .unwrap();
            f.frame();
            f.tree
                .read_widget(&handle, |preview| {
                    assert!(matches!(
                        (&preview.content, &preview.prepared),
                        (PreviewContent::Text(_), PreparedPreview::Text(_))
                            | (PreviewContent::Tabs(_), PreparedPreview::Tabs(_))
                            | (PreviewContent::Segments(_), PreparedPreview::Segments(_))
                            | (PreviewContent::SpinBox(_), PreparedPreview::SpinBox(_))
                            | (PreviewContent::Slider(_), PreparedPreview::Slider(_))
                            | (PreviewContent::Selector(_), PreparedPreview::Selector(_))
                            | (PreviewContent::Radio(_), PreparedPreview::Radio(_))
                            | (PreviewContent::Section(_), PreparedPreview::Section(_))
                            | (PreviewContent::Button(_), PreparedPreview::Button { .. })
                            | (PreviewContent::Checkbox(_) | PreviewContent::Switch(_) | PreviewContent::ListRow(_), PreparedPreview::None)
                    ));
                })
                .unwrap();
            let mut independent = Fixture::new(
                Box::new(
                    ControlPreview::new(content.clone(), PreviewState::Rest)
                        .unwrap()
                        .with_density(DensityMode::Compact),
                ),
                theme.clone(),
                210.5,
            );
            assert_eq!(f.signature(), independent.signature(), "a retained kind switch matches a fresh ordinary preparation, owner {index}");
            assert_eq!(f.tree.concrete_mount(f.tree.widget_id_for_node(f.node).unwrap()).as_ref(), Some(&mount));

            f.tree
                .update_widget(&handle, |preview, _| {
                    let before = storage(preview);
                    let kind = std::mem::discriminant(&preview.prepared);
                    assert!(!preview.set_content(content.clone()).unwrap());
                    let mut invalid = TextPreview::new("valid document");
                    invalid.placeholder = Some("invalid\nlabel".into());
                    assert_eq!(preview.set_content(PreviewContent::Text(invalid)), Err(PreviewError::InvalidContent));
                    assert_eq!(preview.content(), &content);
                    assert_eq!(std::mem::discriminant(&preview.prepared), kind);
                    assert_eq!(storage(preview), before, "refusal and equal echoes preserve the current payload");
                    assert!(!preview.needs_update());
                })
                .unwrap();
            assert!(!f.frame().visual_changed);
            assert!(!independent.frame().needs_next_frame);
        }

        // A same-component paint-only update retains its already measured text.
        f.tree
            .update_widget(&handle, |preview, _| {
                let before = storage(preview);
                let mut next = preview.content().clone();
                let PreviewContent::Text(value) = &mut next else {
                    panic!("returned to Text");
                };
                value.alignment = crate::core::paragraph::TextAlign::Right;
                assert!(preview.set_content(next).unwrap());
                assert!(!preview.layout_dirty);
                assert!(preview.paint_dirty);
                assert_eq!(storage(preview), before);
            })
            .unwrap();
        f.frame();
        assert!(!f.frame().needs_next_frame);
    }
}

#[test]
fn control_preview_local_density_uses_the_same_stock_measurement_and_palette() {
    for density in [DensityMode::Compact, DensityMode::Regular, DensityMode::Comfortable] {
        let mut declaration = TextPreview::new("Independent density");
        declaration.affixes = crate::widgets::text_field::TextAffixes::new("≈", "ms").unwrap();
        for theme in [Theme::dark(), Theme::light()] {
            let local = ControlPreview::new(PreviewContent::Text(declaration.clone()), PreviewState::Rest)
                .unwrap()
                .with_density(density);
            let mut inherited = theme.clone();
            inherited.set_density(density);
            let mut a = Fixture::new(Box::new(local), theme, 210.5);
            let mut b = Fixture::new(
                Box::new(
                    TextField::new()
                        .with_text("Independent density")
                        .with_affixes(declaration.affixes.clone())
                        .unwrap(),
                ),
                inherited,
                210.5,
            );
            a.frame();
            b.frame();
            assert_eq!(a.signature(), b.signature());
            assert!(!a.frame().needs_next_frame);
        }
    }

    for density in [DensityMode::Compact, DensityMode::Regular, DensityMode::Comfortable] {
        for theme in [Theme::dark(), Theme::light()] {
            for index in 0..14 {
                let (widget, content, caption) = pair(index, PreviewState::Rest);
                let text_metrics = matches!(content, PreviewContent::Text(_));
                let mut inherited = theme.clone();
                inherited.set_density(density);
                let preview = ControlPreview::new(content, PreviewState::Rest).unwrap().with_density(density);
                let mut a = Fixture::new(Box::new(preview), theme.clone(), 283.0);
                let mut b = Fixture::new(widget, inherited, 283.0);
                a.frame();
                b.frame();
                assert_eq!(a.signature(), b.signature(), "initial owner {index}, {density:?}");

                let palette = if theme.is_dark() { Theme::light() } else { Theme::dark() };
                let mut metrics = palette.clone();
                metrics.typography.font_size += 0.75;
                metrics.typography.baseline_offset += 0.625;
                for next in [palette, metrics] {
                    let before = a.signature();
                    let palette_changed = a.theme.is_dark() != next.is_dark();
                    let mut live_theme = next.clone();
                    live_theme.set_density(density);
                    a.tree.invalidate_theme(a.root, &a.theme, &next);
                    b.tree.invalidate_theme(b.root, &b.theme, &live_theme);
                    a.theme = next;
                    b.theme = live_theme;
                    a.frame();
                    b.frame();
                    let actual = a.signature();
                    assert_eq!(actual, b.signature(), "changed owner {index}, {density:?}, caption={caption}");
                    if !caption.is_empty() {
                        assert!(actual.iter().any(|entry| entry.contains(caption)), "actual caption must survive the transition");
                    }
                    // Font/baseline edits must move actual text-editor output.
                    // Fixed stock glyphs and section typography can lawfully
                    // retain identical ink while still matching the live owner.
                    if palette_changed || text_metrics {
                        assert_ne!(before, actual, "changed Theme must reach owner {index}, {density:?}");
                    }
                    assert!(!a.frame().visual_changed);
                    assert!(!a.frame().needs_next_frame);
                }
            }
        }
    }
}

#[test]
fn authored_button_icon_routed_local_activation_and_child_refusal() {
    use crate::{
        core::icon::{IconId, IconSize},
        widgets::button::ButtonPresentationError,
    };
    use std::{cell::Cell, rc::Rc};

    for icon in [None, Some(IconId::REFRESH)] {
        for policy in [ButtonPresentation::Text, ButtonPresentation::Icon, ButtonPresentation::TextAndIcon] {
            let calls = Rc::new(Cell::new(0));
            let sink = calls.clone();
            let mut button = Button::with_text("Reload independent entries");
            if let Some(icon) = icon {
                button = button.try_with_icon(icon, IconSize::M).unwrap();
            }
            let button = button.try_with_presentation(policy).unwrap().on_click(move || sink.set(sink.get() + 1));
            let mut f = Fixture::new(Box::new(button), Theme::dark(), 210.5);
            f.state(PreviewState::Pressed);
            assert_eq!(calls.get(), 0);
            let pos = f.tree.get_absolute_paint_rect(f.node).unwrap().center();
            f.route(FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            });
            assert_eq!(calls.get(), 1);
            assert!(matches!(Button::new(f.node).try_with_icon(IconId::REFRESH, IconSize::M), Err(ButtonPresentationError::ChildBacked)));
        }
    }
}

#[test]
fn control_preview_text_selection_empty_caret_and_rejected_grapheme_are_passive() {
    fn text_nodes(nodes: &[SceneNode], out: &mut Vec<crate::core::scene::TextNode>) {
        for node in nodes {
            match node {
                SceneNode::Text(run) => out.push(run.clone()),
                SceneNode::Clip(group) => text_nodes(&group.children, out),
                _ => {}
            }
        }
    }

    for theme in [Theme::dark(), Theme::light()] {
        for value in ["", "Independent reading"] {
            let mut content = TextPreview::new(value);
            content.affixes = crate::widgets::text_field::TextAffixes::new("≈", "ms").unwrap();
            content.selection = Some(0..value.len());
            content.caret = Some(value.len());
            let mut f = Fixture::new(Box::new(ControlPreview::new(PreviewContent::Text(content), PreviewState::Focus).unwrap()), theme.clone(), 150.25);
            let owner = f.tree.widget_id_for_node(f.node).unwrap();
            let fragment = f.frames.local_fragment(owner).unwrap();
            let mut runs = Vec::new();
            text_nodes(&fragment, &mut runs);
            assert!(runs.iter().any(|run| run.text == "≈"));
            assert!(runs.iter().any(|run| run.text == "ms"));
            let marks: Vec<_> = runs.iter().flat_map(|run| run.backgrounds.iter()).collect();
            assert_eq!(marks.len(), if value.is_empty() { 1 } else { 2 });
            let caret = marks.last().unwrap();
            assert_eq!(caret.width, theme.typography.caret_thickness);
            assert!(caret.height > 0.0 && caret.height < 28.0);
            assert_eq!(f.domains.primary_state().focus_manager.focused(), None);
            assert!(!f.frame().needs_next_frame);
        }
    }

    let mut invalid = TextPreview::new("e\u{301}");
    invalid.caret = Some(1);
    assert!(matches!(ControlPreview::new(PreviewContent::Text(invalid), PreviewState::Focus), Err(PreviewError::InvalidValue)));
}

#[test]
fn control_preview_editor_color_key_uses_current_neutral_recipe() {
    for mut theme in [Theme::dark(), Theme::light()] {
        assert_eq!(theme.text_field_base_color(), theme.ordinary_input_chrome(crate::core::theme::ControlChromeState::Idle).chrome.fill);
        let authored = crate::core::paint::Color::from_hex(0x5A3729);
        theme.colors.surfaces.content = authored;
        assert_eq!(theme.text_field_base_color(), Some(authored));
    }
}
