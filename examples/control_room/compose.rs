//! Ordinary application recipes; all measurement and placement stay with stock owners.

pub(super) mod panes;

use halcyon::{
    core::{
        composition::{mount, scroll_area, underlay, viewport_content, widget},
        layout::{Alignment, EdgeInsets, FlexParams, Justification},
        math::Size,
        widget::Widget,
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    widgets::{
        flex::{Flex, SurfaceEdge, SurfaceRole, SurfaceTreatment},
        label::{Label, LabelColorRole},
    },
};

pub(super) fn put<W: Widget + 'static>(tree: &mut WidgetTree, parent: NodeId, value: W, params: FlexParams) -> WidgetHandle<W> {
    mount(tree, parent, widget(value).with_flex(params).capture()).expect("ordinary application control")
}

pub(super) fn flow(tree: &mut WidgetTree, parent: NodeId, value: Flex, params: FlexParams) -> NodeId {
    let handle = put(tree, parent, value, params);
    tree.resolve_widget(&handle).expect("mounted flow")
}

pub(super) fn row(tree: &mut WidgetTree, parent: NodeId, params: FlexParams, gap: f32) -> NodeId {
    flow(tree, parent, Flex::row().with_spacing(gap).with_align_items(Alignment::Center), params)
}

pub(super) fn column(tree: &mut WidgetTree, parent: NodeId, params: FlexParams, gap: f32) -> NodeId {
    flow(tree, parent, Flex::column().with_spacing(gap).with_align_items(Alignment::Stretch), params)
}

pub(super) fn padded(tree: &mut WidgetTree, parent: NodeId, params: FlexParams, insets: EdgeInsets, gap: f32) -> NodeId {
    flow(tree, parent, Flex::column().with_spacing(gap).with_padding(insets).with_align_items(Alignment::Stretch), params)
}

pub(super) fn inset(horizontal: f32, vertical: f32) -> EdgeInsets {
    EdgeInsets {
        left:   horizontal,
        right:  horizontal,
        top:    vertical,
        bottom: vertical,
    }
}

pub(super) fn surface(tree: &mut WidgetTree, parent: NodeId, params: FlexParams, role: SurfaceRole, seam: Option<SurfaceEdge>) -> NodeId {
    let mut treatment = SurfaceTreatment::new(role);
    if let Some(edge) = seam {
        treatment = treatment.with_seam(edge);
    }
    let (_, content) = mount(
        tree,
        parent,
        underlay(widget(Flex::column().with_surface(treatment)), widget(Flex::column().with_align_items(Alignment::Stretch)).capture()).with_flex(params),
    )
    .expect("ordinary pane surface and content");
    tree.resolve_widget(&content).expect("pane content")
}

pub(super) fn scroll(tree: &mut WidgetTree, parent: NodeId, params: FlexParams, minimum: Size, body: Flex) -> NodeId {
    let content = if minimum == Size::zero() {
        mount(tree, parent, scroll_area(widget(body).capture()).with_horizontal_scrollbar(true).with_flex(params))
    } else {
        mount(
            tree,
            parent,
            scroll_area(viewport_content(minimum, widget(body).capture()).expect("finite authored minimum"))
                .with_horizontal_scrollbar(true)
                .with_flex(params),
        )
    }
    .expect("ordinary pane viewport");
    tree.resolve_widget(&content).expect("scroll content")
}

pub(super) fn body(tree: &mut WidgetTree, parent: NodeId) -> NodeId {
    scroll(tree, parent, FlexParams::new(1.0, 1.0, 1.0), Size::zero(), Flex::column().with_align_items(Alignment::Stretch))
}

pub(super) fn commands(tree: &mut WidgetTree, parent: NodeId, horizontal_inset: f32) -> NodeId {
    flow(
        tree,
        parent,
        Flex::row()
            .with_spacing(8.0)
            .with_align_items(Alignment::Center)
            .with_justify_content(Justification::End)
            .with_padding(inset(horizontal_inset, 7.0)),
        FlexParams::fixed(40.0),
    )
}

pub(super) fn label(tree: &mut WidgetTree, parent: NodeId, text: impl Into<String>) -> WidgetHandle<Label> {
    put(tree, parent, Label::new(text), FlexParams::default())
}

pub(super) fn muted(tree: &mut WidgetTree, parent: NodeId, text: impl Into<String>) -> WidgetHandle<Label> {
    put(tree, parent, Label::new(text).with_size(12.0).with_color_role(LabelColorRole::Secondary), FlexParams::default())
}
