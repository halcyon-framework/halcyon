//! Install checked shells and their private content slots before publication.

use std::{cell::Cell, collections::BTreeMap, rc::Rc};

use halcyon::{
    core::{
        composition::{Mount, build, flex, group_box, insert_child, mount, remove_child, scroll_area, split_pane, widget},
        layout::{Axis, FlexParams},
        widget::Widget,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    prelude::{Flex, Label, TextField},
    widgets::{
        auxiliary_text::AuxiliaryText,
        container::Container,
        section_header::SectionHeader,
        segmented_control::{Segment, SegmentedControl},
        tab_switcher::TabSwitcher,
        text_area::TextArea,
        time_picker::TimePicker,
    },
};

use super::{LiveError, controls, params};
use crate::{
    catalog::{SlotName, WidgetSpec},
    document::{CONTENT, Key, Node},
};

pub(super) type Installation = BTreeMap<Key, MountedNode>;

pub(super) struct Tabs {
    pub selector: WidgetHandle<SegmentedControl>,
    pub switcher: WidgetHandle<TabSwitcher>,
    pub active:   Rc<Cell<usize>>,
}

pub(super) struct MountedNode {
    pub root:    WidgetHandle<dyn Widget>,
    pub control: WidgetHandle<dyn Widget>,
    pub slots:   BTreeMap<SlotName, WidgetHandle<Flex>>,
    pub tabs:    Option<Tabs>,
}

impl MountedNode {
    fn new(root: WidgetHandle<dyn Widget>) -> Self {
        Self {
            control: root.clone(),
            root,
            slots: BTreeMap::new(),
            tabs: None,
        }
    }

    fn slot(mut self, name: &str, body: WidgetHandle<Flex>) -> Self {
        self.slots.insert(name.into(), body);
        self
    }
}

#[derive(Clone, Copy)]
pub(super) struct Gap<'a> {
    parent: &'a WidgetHandle<Flex>,
    index:  usize,
    params: FlexParams,
}

impl Gap<'_> {
    fn put<R: Mount>(self, tree: &mut WidgetTree, recipe: R) -> Result<(WidgetHandle<dyn Widget>, R::Output), LiveError> {
        Ok(insert_child(tree, self.parent, self.index, recipe)?)
    }

    pub fn plain<W: Widget>(self, tree: &mut WidgetTree, control: W) -> Result<MountedNode, LiveError> {
        let (root, ()) = self.put(tree, widget(control).with_flex(self.params))?;
        Ok(MountedNode::new(root))
    }

    fn scaffold<R>(
        self,
        tree: &mut WidgetTree,
        root: WidgetHandle<dyn Widget>,
        prepare: impl FnOnce(&mut WidgetTree, &WidgetHandle<dyn Widget>) -> Result<R, LiveError>,
    ) -> Result<R, LiveError> {
        match prepare(tree, &root) {
            Ok(value) => Ok(value),
            Err(error) => {
                remove_child(tree, self.parent, &root).expect("the provisional shell remains a direct child");
                Err(error)
            }
        }
    }

    fn framed<R: Mount>(self, tree: &mut WidgetTree, sizing: controls::FrameSizing, recipe: R) -> Result<(MountedNode, R::Output), LiveError> {
        let (root, ()) = self.put(tree, widget(controls::ControlFrame::new(sizing)).with_flex(self.params))?;
        self.scaffold(tree, root, |tree, root| {
            let owner = tree.resolve_widget(root)?;
            let content = mount(tree, owner, recipe)?;
            let children = tree.children(owner);
            let [control] = children.as_slice() else {
                unreachable!("a control frame installs one child")
            };
            let mut mounted = MountedNode::new(root.clone());
            mounted.control = tree.any_widget_handle(*control)?;

            Ok((mounted, content))
        })
    }
}

pub(super) fn shell(tree: &mut WidgetTree, parent: &WidgetHandle<Flex>, index: usize, node: &Node) -> Result<MountedNode, LiveError> {
    let gap = Gap {
        parent,
        index,
        params: params(node),
    };
    let body = || widget(controls::column()).capture();

    match &node.widget {
        WidgetSpec::Flex(config) => {
            let (root, slot) = gap.put(tree, widget(controls::flex_style(config)).with_flex(gap.params).capture())?;
            Ok(MountedNode::new(root).slot(CONTENT, slot))
        }
        WidgetSpec::Container(config) => content_shell(tree, gap, controls::sized(config.width, config.height), None, None, |container| container),
        WidgetSpec::GroupBox(config) => {
            let (mounted, content) = gap.framed(tree, controls::FrameSizing::Content(Axis::Horizontal), group_box(&config.title, body()))?;
            Ok(mounted.slot(CONTENT, content))
        }
        WidgetSpec::Card(config) => content_shell(tree, gap, controls::CardSurface::new(config.radius), Some(&config.title), None, |card| &mut card.container),
        WidgetSpec::WindowRegion(config) => {
            content_shell(tree, gap, controls::sized(config.width, config.height), Some(&config.title), None, |container| container)
        }
        WidgetSpec::FormSection(config) => {
            content_shell(tree, gap, controls::sized(None, None), Some(&config.title), config.description.as_deref(), |container| container)
        }
        WidgetSpec::ScrollArea(_) => {
            let (mounted, content) = gap.framed(tree, controls::FrameSizing::ScrollArea, scroll_area(body()))?;
            Ok(mounted.slot(CONTENT, content))
        }
        WidgetSpec::TextField(config) => {
            let editor = TextField::new()
                .with_max_len(Some(crate::LIMITS.text_bytes))
                .with_text(&config.initial)
                .with_placeholder(&config.placeholder);
            let (mounted, ()) = gap.framed(tree, controls::FrameSizing::Content(Axis::Horizontal), widget(editor))?;
            Ok(mounted)
        }
        WidgetSpec::TextArea(config) => {
            let editor = TextArea::new().with_min_height(72.0).with_max_height(240.0).with_text(&config.initial);
            let (mounted, ()) = gap.framed(tree, controls::FrameSizing::ScrollControl, widget(editor))?;
            Ok(mounted)
        }
        WidgetSpec::TimePicker(config) => {
            let picker = TimePicker::new(controls::time(config.hour, config.minute, config.second)).with_seconds(config.show_seconds);
            let (mounted, ()) = gap.framed(tree, controls::FrameSizing::ScrollControl, widget(picker))?;
            Ok(mounted)
        }
        WidgetSpec::ComboBox(config) => {
            let combo = controls::combo(config, &node.key)?;
            let content = build(|scope| {
                if let Some(label) = &config.label {
                    scope.mount(widget(Label::new(label)))?;
                }
                scope.mount(widget(combo).capture())
            });
            let (root, choice) = gap.put(tree, flex(controls::column().with_spacing(3.0), content).with_flex(gap.params))?;
            let mut installed = MountedNode::new(root);
            installed.control = choice.erase();
            Ok(installed)
        }
        WidgetSpec::SplitLayout(config) => {
            let axis = controls::axis(config.direction);
            let recipe = split_pane(axis, body(), body()).initial_ratio(config.ratio);
            let (mounted, (first, second)) = gap.framed(tree, controls::FrameSizing::Content(axis), recipe)?;
            Ok(mounted.slot("first", first).slot("second", second))
        }
        WidgetSpec::TabLayout(config) => tabs(tree, gap, config),
        spec => controls::leaf(tree, gap, spec),
    }
}

fn content_shell<W: Widget>(
    tree: &mut WidgetTree,
    gap: Gap<'_>,
    shell: W,
    title: Option<&str>,
    subtitle: Option<&str>,
    container: fn(&mut W) -> &mut Container,
) -> Result<MountedNode, LiveError> {
    let mounted = gap.plain(tree, shell)?;
    gap.scaffold(tree, mounted.root, |tree, root| {
        let owner = tree.resolve_widget(root)?;
        let (outer, body) = mount(
            tree,
            owner,
            flex(
                controls::column(),
                build(|scope| {
                    if let Some(title) = title {
                        scope.mount(widget(SectionHeader::new(title)))?;
                    }
                    if let Some(subtitle) = subtitle {
                        scope.mount(widget(AuxiliaryText::new(subtitle)))?;
                    }
                    scope.mount(widget(controls::column()).capture())
                }),
            )
            .capture(),
        )?;
        // The Container measures the direct stack, including its heading and description.
        let outer_node = tree.resolve_widget(&outer)?;
        let handle = tree.typed_widget_handle(root)?;
        tree.update_widget(&handle, |widget, effects| {
            container(widget).child = Some(outer_node);
            effects.invalidate_layout();
        })?;

        Ok(MountedNode::new(root.clone()).slot(CONTENT, body))
    })
}

fn tabs(tree: &mut WidgetTree, gap: Gap<'_>, config: &crate::catalog::TabOptions) -> Result<MountedNode, LiveError> {
    let selected = config.panels.iter().position(|panel| panel.key == config.selected).expect("validated tab key");
    let active = Rc::new(Cell::new(selected));
    let choice = {
        let active = active.clone();
        SegmentedControl::new(config.panels.iter().map(|panel| Segment::new(&panel.label)).collect(), selected).on_change(move |index| active.set(index))
    };

    let (root, (selector, switcher)) = gap.put(
        tree,
        flex(controls::column(), (widget(choice).capture(), widget(TabSwitcher::new(active.clone())).capture().with_flex(FlexParams::flexible(1.0))))
            .with_flex(gap.params),
    )?;
    gap.scaffold(tree, root, |tree, root| {
        let node = tree.resolve_widget(&switcher)?;
        let id = tree.widget_id_for_node(node).expect("new tab multiplexer identity");
        tree.update_widget(&selector, |selector, _| selector.add_invalidate_target(id))?;

        let mut installed = MountedNode::new(root.clone());
        installed.tabs = Some(Tabs { selector, switcher, active });
        for panel in &config.panels {
            let content = mount(tree, node, widget(controls::column()).capture())?;
            installed.slots.insert(panel.key.clone(), content);
        }

        Ok(installed)
    })
}

pub(super) fn branches(tree: &mut WidgetTree, parent: &WidgetHandle<Flex>, start: usize, nodes: &[Node]) -> Result<Installation, LiveError> {
    let mut candidates = Installation::new();
    for (offset, node) in nodes.iter().enumerate() {
        let result = branch(tree, parent, start + offset, node, &mut candidates);
        if let Err(error) = result {
            rollback(tree, parent, &nodes[..=offset], &candidates);
            return Err(error);
        }
    }

    Ok(candidates)
}

fn branch(tree: &mut WidgetTree, parent: &WidgetHandle<Flex>, index: usize, node: &Node, mounted: &mut Installation) -> Result<(), LiveError> {
    let installed = shell(tree, parent, index, node)?;
    let slots = installed.slots.clone();
    mounted.insert(node.key.clone(), installed);
    for (name, children) in &node.slots {
        for (index, child) in children.iter().enumerate() {
            branch(tree, &slots[name], index, child, mounted)?;
        }
    }

    Ok(())
}

pub(super) fn rollback(tree: &mut WidgetTree, parent: &WidgetHandle<Flex>, nodes: &[Node], mounts: &Installation) {
    for node in nodes.iter().rev() {
        if let Some(mount) = mounts.get(&node.key) {
            remove_child(tree, parent, &mount.root).expect("provisional branch remains removable before publication");
        }
    }
}
