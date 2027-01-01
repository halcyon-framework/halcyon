use super::*;
use halcyon::{
    core::{
        app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree},
        math::Point,
        rect_authority::LayoutAuthorityGuard,
        theme::{DensityMode, Theme},
        widget::{LayoutContext, Widget},
        widget_tree::NodeId,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{combo_box::ComboBox, text_field::TextField},
};

#[track_caller]
pub(super) fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.03, "{a} differs from {b}");
}

fn abs(tree: &WidgetTree, node: NodeId) -> RectF {
    tree.get_absolute_paint_rect(node).unwrap()
}

fn label(tree: &WidgetTree, text: &str) -> NodeId {
    tree.iter_nodes()
        .find_map(|(id, node)| node.widget().as_any().downcast_ref::<Label>().filter(|label| label.text == text).map(|_| id))
        .unwrap_or_else(|| panic!("missing {text}"))
}

fn within(tree: &WidgetTree, node: NodeId, parent: NodeId) -> bool {
    let mut current = Some(node);
    while let Some(node) = current {
        if node == parent {
            return true;
        }
        current = tree.parent(node);
    }
    false
}

fn label_in(tree: &WidgetTree, parent: NodeId, text: &str) -> NodeId {
    tree.iter_nodes()
        .find_map(|(id, node)| {
            (within(tree, id, parent) && node.widget().as_any().downcast_ref::<Label>().is_some_and(|label| label.text == text)).then_some(id)
        })
        .unwrap_or_else(|| panic!("missing {text} in mounted form"))
}

pub(super) fn inspector_root(tree: &WidgetTree) -> NodeId {
    let mut node = label(tree, "I/O address");
    let mut group = None;
    while !tree.node(node).unwrap().widget().as_any().is::<halcyon::widgets::scroll_area::ScrollArea>() {
        if tree.node(node).unwrap().widget().as_any().is::<halcyon::widgets::ControlAlignmentGroup>() {
            group = Some(node);
        }

        node = tree.parent(node).unwrap();
    }

    group.expect("the Inspector's outer aligned form owner")
}

pub(super) fn inspector_rows(tree: &WidgetTree, root: NodeId) -> Vec<NodeId> {
    // Logical rows exclude the non-painted section-padding containers.
    let mut rows = Vec::new();
    for (node, widget) in tree.iter_nodes().filter(|(node, _)| within(tree, *node, root)) {
        if widget.widget().as_any().is::<halcyon::widgets::form_row::FormRow>() {
            let parent = tree.parent(node).unwrap();
            if tree
                .node(parent)
                .unwrap()
                .widget()
                .as_any()
                .is::<halcyon::widgets::retained_slot::RetainedSlot>()
            {
                rows.push(parent);
            }
        }

        if widget.widget().as_any().is::<halcyon::widgets::section_surfaces::DisclosureSectionHeader>() {
            let mut slot = node;
            while tree.parent(slot) != Some(root) {
                slot = tree.parent(slot).unwrap();
            }

            rows.push(slot);
        }
    }

    rows
}

fn field(tree: &WidgetTree, text: &str) -> NodeId {
    tree.iter_nodes()
        .find_map(|(id, node)| {
            node.widget()
                .as_any()
                .downcast_ref::<TextField>()
                .filter(|field| field.text() == text)
                .map(|_| id)
        })
        .unwrap_or_else(|| panic!("missing field {text}"))
}

pub(super) fn affix_run_fits(tree: &WidgetTree, node: NodeId, theme: &Theme, text: &mut FontManagerTextEngine, unit: &str) -> RectF {
    use halcyon::core::{
        animation::Timeline,
        event::KeyboardAuthorityMode,
        icons::builtin_registry,
        scene::{SceneBuilder, SceneNode},
        widget::PaintContext,
    };

    fn find(nodes: &[SceneNode], clip: Option<RectF>, unit: &str) -> Option<(halcyon::core::scene::TextNode, RectF)> {
        for node in nodes {
            let found = match node {
                SceneNode::Text(run) if run.text == unit => Some((run.clone(), clip.expect("actual affix clip"))),
                SceneNode::Clip(node) => find(&node.children, clip.map_or(Some(node.rect), |clip| clip.intersection(&node.rect)), unit),
                SceneNode::RetainedFragment(node) => find(&node.children, clip, unit),
                _ => None,
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }

    let rect = tree.get_rect(node).unwrap();
    let font_size = (theme.typography.font_size - 1.0).max(10.0);
    let expected_width = measure(theme, text, &[unit], font_size);
    let icons = builtin_registry();
    let timeline = Timeline::default();
    let interpolated = Default::default();
    let mut scene = SceneBuilder::new();
    let mut hits = Vec::new();
    let mut tips = Vec::new();
    let mut cx = PaintContext::new(
        tree,
        &mut scene,
        theme,
        text,
        &icons,
        0,
        &timeline,
        &interpolated,
        &mut hits,
        &mut tips,
        1.0,
        None,
        KeyboardAuthorityMode::Navigation,
    );
    tree.node(node).unwrap().widget().paint(&mut cx, rect, &[]);
    let (emitted, clip) = find(&scene.build().root, None, unit).expect("the complete ordinary TextField affix is emitted");
    assert!(expected_width > 0.0);
    assert!(clip.x >= rect.x && clip.right() <= rect.right() + 0.03);
    assert!(
        emitted.position.x >= clip.x - 0.03 && emitted.position.x + expected_width <= clip.right() + 0.03,
        "complete {unit} run fits the actual field clip: {emitted:?}, {clip:?}, {}",
        expected_width
    );
    assert_eq!(emitted.text, unit);
    assert!((emitted.font_size - font_size).abs() < 0.03);

    clip
}

fn row_editors(tree: &WidgetTree, _parent: NodeId, caption: NodeId) -> Vec<RectF> {
    let parent = tree.parent(caption).expect("mounted FormRow caption");
    let c = abs(tree, caption);
    let mut fields: Vec<_> = tree
        .children(parent)
        .into_iter()
        .filter(|&node| node != caption)
        .map(|node| abs(tree, node))
        .filter(|r| r.width > 0.0 && r.height <= 40.0 && (r.center().y - c.center().y).abs() < 0.1)
        .collect();
    fields.sort_by(|a, b| a.x.total_cmp(&b.x));
    fields
}

fn measure(theme: &Theme, text: &mut FontManagerTextEngine, names: &[&str], size: f32) -> f32 {
    let mut tree = WidgetTree::new();
    let _layout = LayoutAuthorityGuard::enter();
    let mut cx = LayoutContext::new(&mut tree, text, theme);
    names
        .iter()
        .map(|name| {
            Label::new(*name)
                .with_size(size)
                .layout(&mut cx, Constraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY), &[])
                .size
                .width
        })
        .fold(0.0, f32::max)
}

const PAIRED_PLAN_CAPTIONS: [[&str; 9]; 2] = [
    [
        "Patient ID",
        "Plan name",
        "Treatment site",
        "Target",
        "Total dose",
        "Fractions",
        "Machine",
        "Energy",
        "Technique",
    ],
    [
        "Intent",
        "Physician",
        "Planner",
        "Prescribe to",
        "Dose per fraction",
        "Schedule",
        "Dose engine",
        "Dose grid",
        "Isocenter",
    ],
];

pub(super) fn paired_plan_caption_width(theme: &Theme, text: &mut FontManagerTextEngine) -> f32 {
    let names: Vec<_> = PAIRED_PLAN_CAPTIONS.into_iter().flatten().collect();
    measure(theme, text, &names, ui::CAPTION_SIZE)
}

fn paired_plan(tree: &WidgetTree, theme: &Theme, text: &mut FontManagerTextEngine) {
    let patient = field(tree, "RT-26-08814");
    let mut parent = tree.parent(patient).unwrap();
    while !tree.node(parent).unwrap().widget().as_any().is::<halcyon::widgets::scroll_area::ScrollArea>() {
        parent = tree.parent(parent).unwrap();
    }
    let width = paired_plan_caption_width(theme, text);
    let columns = PAIRED_PLAN_CAPTIONS;
    let mut edges = Vec::new();
    let right_caption = abs(tree, label(tree, "Intent")).x;
    for (index, column) in columns.into_iter().enumerate() {
        let mut expected = None;
        let mut caption_left = None;
        for name in column {
            let caption = label_in(tree, parent, name);
            let c = abs(tree, caption);
            if let Some(left) = caption_left {
                close(c.x, left);
            } else {
                caption_left = Some(c.x);
            }
            let fields: Vec<_> = row_editors(tree, parent, caption)
                .into_iter()
                .filter(|r| if index == 0 { r.right() <= right_caption } else { r.x >= right_caption })
                .collect();
            assert!(!fields.is_empty(), "{name} has a real editor region");
            let edge = (fields[0].x, fields.last().unwrap().right());
            close(edge.0 - c.x - width, 10.0);
            if let Some((left, right)) = expected {
                close(edge.0, left);
                close(edge.1, right);
            } else {
                expected = Some(edge);
            }
        }
        edges.push(expected.unwrap());
    }
    close(edges[0].1 - edges[0].0, edges[1].1 - edges[1].0);
    close(abs(tree, label(tree, "Intent")).x - edges[0].1, 29.0);

    for names in [["Lateral", "Vertical", "Longitudinal"], ["Protocol", "Match to", "Tolerance"]] {
        let width = measure(theme, text, &["Lateral", "Vertical", "Longitudinal", "Protocol", "Match to", "Tolerance"], ui::CAPTION_SIZE);
        let mut edge = None;
        for name in names {
            let caption = label(tree, name);
            let c = abs(tree, caption);
            let candidates = row_editors(tree, parent, caption);
            let right = name == "Protocol" || name == "Match to" || name == "Tolerance";
            let candidates: Vec<_> = candidates
                .into_iter()
                .filter(|r| {
                    if right {
                        r.x > abs(tree, label(tree, "Protocol")).x
                    } else {
                        r.right() < abs(tree, label(tree, "Protocol")).x
                    }
                })
                .collect();
            let first = candidates.first().unwrap_or_else(|| panic!("missing framed editor for {name}"));
            let last = candidates.last().unwrap();
            close(first.x - c.x - width, 10.0);
            if let Some((left, right)) = edge {
                close(first.x, left);
                close(last.right(), right);
            } else {
                edge = Some((first.x, last.right()));
            }
        }
    }
}

fn dialogs(tree: &WidgetTree, theme: &Theme, text: &mut FontManagerTextEngine) {
    let names = ["Equipment", "Loop", "New setpoint", "Ramp rate", "Reason", "Approver"];
    let width = measure(theme, text, &names, ui::CAPTION_SIZE);
    let parent = tree.parent(label(tree, "New setpoint")).unwrap();
    let mut edge = None;
    for name in names {
        let caption = label(tree, name);
        let c = abs(tree, caption);
        let editors = row_editors(tree, parent, caption);
        assert_eq!(editors.len(), 1, "one shared outer field for {name}");
        let r = editors[0];
        close(r.x - c.x - width, 10.0);
        if let Some((left, right)) = edge {
            close(r.x, left);
            close(r.right(), right);
        } else {
            edge = Some((r.x, r.right()));
        }
    }
    let caption = label(tree, "Type tag to confirm");
    let editors = row_editors(tree, tree.parent(caption).unwrap(), caption);
    assert_eq!(editors.len(), 1);
    close(editors[0].x - abs(tree, caption).x - measure(theme, text, &["Type tag to confirm"], ui::CAPTION_SIZE), 10.0);
}

fn grouped_form(tree: &WidgetTree) {
    for value in ["PIC-2041", "K-2101 discharge pressure", "AI-04.12"] {
        let input = field(tree, value);
        let parent = tree.parent(input).unwrap();
        close(abs(tree, input).right(), abs(tree, parent).right() - 12.0);
        let mut section = parent;
        while !tree
            .node(section)
            .unwrap()
            .widget()
            .as_any()
            .is::<halcyon::widgets::retained_slot::RetainedSlot>()
        {
            section = tree.parent(section).unwrap();
        }
        close(abs(tree, parent).width, abs(tree, section).width);
    }
}

fn inspector(tree: &WidgetTree, theme: &Theme, text: &mut FontManagerTextEngine) -> f32 {
    let names = [
        "Tag",
        "Type",
        "I/O address",
        "Area",
        "Mode",
        "Setpoint",
        "Master",
        "Output",
        "High",
        "Low",
        "On delay",
        "Off delay",
        "Raw",
        "Scaled",
        "Damping",
        "Low-flow cut-off",
        "P / I / D",
        "Enabled",
        "Unit",
    ];
    let width = measure(theme, text, &names, ui::CAPTION_SIZE);
    let root = inspector_root(tree);
    let mut expected = None;
    for name in names {
        let caption = tree
            .iter_nodes()
            .find_map(|(id, node)| {
                if !node.widget().as_any().downcast_ref::<Label>().is_some_and(|label| label.text == name) {
                    return None;
                }
                let mut current = Some(id);
                while let Some(node) = current {
                    if node == root {
                        return Some(id);
                    }
                    current = tree.parent(node);
                }
                None
            })
            .unwrap();
        let c = abs(tree, caption);
        if c.width == 0.0 || c.height == 0.0 {
            continue;
        }
        let parent = tree.parent(caption).unwrap();
        let mut fields: Vec<_> = tree
            .children(parent)
            .into_iter()
            .filter(|&node| node != caption)
            .map(|node| abs(tree, node))
            .filter(|r| r.width > 0.0 && r.height > 0.0)
            .collect();
        fields.sort_by(|a, b| a.x.total_cmp(&b.x));
        let start = fields[0].x;
        close(start - c.x - width, 10.0);
        if let Some((left, caption_left, end)) = expected {
            close(start, left);
            close(c.x, caption_left);
            close(fields.last().unwrap().right(), end);
        } else {
            expected = Some((start, c.x, fields.last().unwrap().right()));
        }
    }
    let unit = tree
        .iter_nodes()
        .find_map(|(id, node)| {
            node.widget()
                .as_any()
                .downcast_ref::<TextField>()
                .filter(|field| field.affixes().suffix == "rpm/min")
                .map(|_| id)
        })
        .expect("stock joined Max step field");
    let clip = affix_run_fits(tree, unit, theme, text, "rpm/min");
    assert!(clip.width >= measure(theme, text, &["rpm/min"], 12.0));
    expected.unwrap().0
}

fn density(tree: &WidgetTree, theme: &Theme, text: &mut FontManagerTextEngine) {
    let mut patients: Vec<_> = tree
        .iter_nodes()
        .filter_map(|(node, widget)| {
            widget
                .widget()
                .as_any()
                .downcast_ref::<Label>()
                .filter(|label| label.text == "Patient")
                .map(|_| node)
        })
        .collect();
    patients.sort_by(|&a, &b| abs(tree, a).x.total_cmp(&abs(tree, b).x));
    assert_eq!(patients.len(), 3);
    for (index, patient) in patients.into_iter().enumerate() {
        let preset = [DensityMode::Compact, DensityMode::Regular, DensityMode::Comfortable][index];
        let size = Theme::dark_with_density(preset).typography.font_size - 1.0;
        let width = measure(theme, text, &["Patient", "Profile", "Volume"], size);
        let parent = tree.parent(tree.parent(patient).unwrap()).unwrap();
        let mut expected = None;
        for name in ["Patient", "Profile", "Volume"] {
            let caption = label_in(tree, parent, name);
            let c = abs(tree, caption);
            let fields = row_editors(tree, parent, caption);
            assert_eq!(fields.len(), 1, "one bounded {name} assembly in {preset:?}");
            close(fields[0].x - c.x - width, 10.0);
            if name == "Profile" {
                let row = tree.parent(caption).unwrap();
                let assembly = tree.children(row).into_iter().find(|&node| node != caption).unwrap();
                let suffix = tree
                    .children(assembly)
                    .into_iter()
                    .find(|&node| tree.node(node).unwrap().widget().as_any().is::<Label>())
                    .unwrap();
                let choice = tree
                    .iter_nodes()
                    .find_map(|(id, node)| {
                        let widget = node.widget().as_any();
                        let choice = widget.is::<ComboBox>()
                            || widget
                                .downcast_ref::<halcyon::widgets::control_preview::ControlPreview>()
                                .is_some_and(|preview| matches!(preview.content(), halcyon::widgets::control_preview::PreviewContent::Selector(_)));
                        if !choice || abs(tree, id).width <= 0.0 {
                            return None;
                        }
                        let mut ancestor = tree.parent(id);
                        while let Some(node) = ancestor {
                            if node == assembly {
                                return Some(id);
                            }
                            ancestor = tree.parent(node);
                        }
                        None
                    })
                    .expect("actual density profile face");
                close(abs(tree, choice).x, fields[0].x);
                close(abs(tree, choice).right() + 8.0, abs(tree, suffix).x);
            }
            if let Some((left, right)) = expected {
                close(fields[0].x, left);
                close(fields[0].right(), right);
            } else {
                expected = Some((fields[0].x, fields[0].right()));
            }
        }
    }
    let width = measure(theme, text, &["Setpoint", "Mode", "High", "Low"], ui::CAPTION_SIZE);
    for (node, widget) in tree.iter_nodes() {
        let Some(caption) = widget
            .widget()
            .as_any()
            .downcast_ref::<Label>()
            .filter(|label| ["Setpoint", "Mode", "High", "Low"].contains(&label.text.as_str()))
        else {
            continue;
        };
        let parent = tree.parent(node).unwrap();
        let fields = row_editors(tree, parent, node);
        if fields.is_empty() {
            continue;
        }
        close(fields[0].x - abs(tree, node).x - width, 10.0);
        let group = tree.parent(parent).unwrap();
        let mode = tree
            .iter_nodes()
            .find_map(|(id, node)| (within(tree, id, group) && node.widget().as_any().is::<ComboBox>()).then_some(id));
        if caption.text == "Setpoint"
            && let Some(mode) = mode
        {
            close(fields.last().unwrap().right(), abs(tree, mode).right());
        }
    }
}

#[test]
fn control_room_window_fit_caption_columns_measure_once_and_share_retained_edges() {
    let mut text = FontManagerTextEngine::new();
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    for page in [Page::Forms, Page::Console, Page::Density] {
        let shared = Model::shared(page);
        let actions: Actions = Rc::new(|_| {});
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(heading::workspace_column()), None, 0);
        compose::column(&mut tree, root, halcyon::core::layout::FlexParams::fixed(40.0), 0.0);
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
        let mut ui = sheets::mount_board(&mut tree, board, &shared, &actions);
        compose::column(&mut tree, root, halcyon::core::layout::FlexParams::fixed(24.0), 0.0);
        let mut stable = None;
        for theme in [Theme::dark(), Theme::light()] {
            for size in [
                Size::new(1920.0, 1080.0),
                Size::new(3008.0, 1630.0),
                Size::new(1440.0, 960.0),
                Size::new(3008.0, 1630.0),
            ] {
                for tab in if page == Page::Console { vec![0, 1, 0] } else { vec![0] } {
                    if page == Page::Console {
                        shared
                            .lock()
                            .unwrap()
                            .set_value(model::FieldKey("inspector.tab"), model::Value::Choice(tab))
                            .unwrap();
                    }
                    let snapshot = shared.lock().unwrap().clone();
                    ui.project(&mut tree, &snapshot);
                    ui.project_theme(&mut tree, &theme, &snapshot);
                    tree.mark_subtree_dirty(root);
                    ticker.begin_frame();
                    {
                        let _layout = LayoutAuthorityGuard::enter();
                        layout_tree(&mut tree, root, Constraints::tight(size), &theme, &mut text, None);
                        compute_absolute_positions(&mut tree, root, Point::zero());
                        compute_absolute_paint_rects(&mut tree, root, Point::zero());
                        tree.compute_viewports(root);
                    }
                    match page {
                        Page::Forms => {
                            paired_plan(&tree, &theme, &mut text);
                            dialogs(&tree, &theme, &mut text);
                            grouped_form(&tree);
                        }
                        Page::Console => {
                            inspector(&tree, &theme, &mut text);
                        }
                        Page::Density => density(&tree, &theme, &mut text),
                        _ => unreachable!(),
                    }
                    let node = label(
                        &tree,
                        if page == Page::Forms {
                            "Patient ID"
                        } else if page == Page::Console {
                            "I/O address"
                        } else {
                            "Patient"
                        },
                    );
                    let id = tree.widget_id_for_node(node).unwrap();
                    if let Some(previous) = stable {
                        assert_eq!(id, previous);
                    } else {
                        stable = Some(id);
                    }
                }
            }
        }
    }
}
