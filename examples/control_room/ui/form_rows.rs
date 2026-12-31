//! Application composition of measured stock rows; field policy stays in Fields.

use super::*;
use halcyon::{
    core::{
        composition::{Mount, form_row, mount, widget},
        layout::{Alignment, FlexParams},
        widget::Widget,
        widget_tree::NodeId,
    },
    widgets::{
        control_alignment_group::ControlAlignmentGroup,
        flex::Flex,
        form_row::{FormCaption, FormCaptionReserve, FormCaptionStyle, FormRow},
    },
};

pub(crate) struct FormRows<'a> {
    pub tree:   &'a mut WidgetTree,
    pub root:   NodeId,
    style:      FormCaptionStyle,
    inset:      f32,
    body_min:   f32,
    row_height: f32,
    padding:    f32,
}

impl<'a> FormRows<'a> {
    pub fn new(tree: &'a mut WidgetTree, parent: NodeId, captions: &[&str]) -> Self {
        Self::styled(tree, parent, captions, FormCaptionStyle::default(), 12.0)
    }

    pub fn styled(tree: &'a mut WidgetTree, parent: NodeId, captions: &[&str], style: FormCaptionStyle, inset: f32) -> Self {
        let reserve = FormCaptionReserve::new(captions.iter().copied(), style.clone())
            .expect("authored form captions")
            .with_spacing(inset, 10.0)
            .expect("form spacing");
        Self::reserved(tree, parent, reserve, style, inset)
    }

    pub fn reserved(tree: &'a mut WidgetTree, parent: NodeId, reserve: FormCaptionReserve, style: FormCaptionStyle, inset: f32) -> Self {
        let group = mount(tree, parent, widget(ControlAlignmentGroup::column().with_caption_reserve(reserve).with_full_width_rows(true)).capture())
            .expect("ordinary aligned form group");
        let root = tree.resolve_widget(&group).expect("retained form group");

        Self {
            tree,
            root,
            style,
            inset,
            body_min: 0.0,
            row_height: 32.0,
            padding: 3.0,
        }
    }

    pub fn in_pane(grid: &'a mut GridBuilder<'_>, bounds: RectF, captions: &[&str]) -> Self {
        let parent = grid.reserve(bounds, Fit::FixedHeight);
        Self::new(grid.tree, parent, captions)
    }

    pub fn in_reserved(grid: &'a mut GridBuilder<'_>, bounds: RectF, reserve: FormCaptionReserve, style: FormCaptionStyle, inset: f32) -> Self {
        let parent = grid.reserve(bounds, Fit::FixedHeight);
        Self::reserved(grid.tree, parent, reserve, style, inset)
    }

    pub fn padded(tree: &'a mut WidgetTree, parent: NodeId, captions: &[&str], top: f32, bottom: f32) -> Self {
        let body = mount(
            tree,
            parent,
            widget(
                Flex::column()
                    .with_align_items(Alignment::Stretch)
                    .with_padding(halcyon::core::layout::EdgeInsets {
                        left: 0.0,
                        right: 0.0,
                        top,
                        bottom,
                    }),
            )
            .capture(),
        )
        .expect("ordinary form padding");
        let body = tree.resolve_widget(&body).expect("form content");
        Self::new(tree, body, captions)
    }

    pub fn with_body_minimum(mut self, width: f32) -> Self {
        self.body_min = width;
        self
    }

    pub fn with_row_height(mut self, height: f32, padding: f32) -> Self {
        self.row_height = height;
        self.padding = padding;
        self
    }

    fn layout(&self) -> FormRow {
        FormRow::new()
            .with_spacing(self.inset, 10.0)
            .expect("form spacing")
            .with_body_minimum(self.body_min)
            .expect("form body minimum")
            .with_minimum_height(self.row_height)
            .expect("form row height")
            .with_vertical_padding(self.padding)
            .expect("form row padding")
    }

    pub fn add<R: Mount>(&mut self, caption: &str, body: R) -> R::Output {
        self.add_sized(caption, self.row_height, body)
    }

    pub fn add_sized<R: Mount>(&mut self, caption: &str, height: f32, body: R) -> R::Output {
        let caption = FormCaption::new(caption).expect("authored form caption").with_style(self.style.clone());
        let layout = self.layout().with_minimum_height(height).expect("form row height");
        mount(self.tree, self.root, form_row(caption, body).with_layout(layout).with_alignment_member(true)).expect("ordinary leading form row")
    }

    pub fn ordinary<R: Mount>(&mut self, body: R) -> R::Output {
        mount(self.tree, self.root, body).expect("ordinary form content")
    }

    pub fn flow(&mut self, caption: &str) -> NodeId {
        let body = self.add(caption, widget(Flex::row().with_spacing(6.0).with_align_items(Alignment::Center)).capture());
        self.tree.resolve_widget(&body).expect("retained form body")
    }

    pub fn text(&mut self, fields: &mut Fields<'_>, caption: &str, name: &'static str, initial: &str, required: bool) -> WidgetHandle<TextField> {
        fields.text_with(name, initial, required, |field| self.add(caption, widget(field).capture()))
    }

    pub fn number(
        &mut self,
        fields: &mut Fields<'_>,
        caption: &str,
        name: &'static str,
        initial: f64,
        min: f64,
        max: f64,
        decimals: usize,
        prefix: &str,
        unit: &str,
    ) -> WidgetHandle<TextField> {
        fields.unit_number_with(name, initial, min, max, decimals, prefix, unit, |field| self.add(caption, widget(field).capture()))
    }

    pub fn choice(&mut self, fields: &mut Fields<'_>, caption: &str, name: &'static str, options: &[&str], initial: usize) -> WidgetHandle<ComboBox> {
        fields.choice_with(name, options, initial, |field| self.add(caption, widget(field).capture()))
    }

    pub fn segments(&mut self, fields: &mut Fields<'_>, caption: &str, name: &'static str, options: &[&str], initial: usize) -> WidgetHandle<SegmentedControl> {
        fields.segments_with(name, options, initial, |field| self.add(caption, widget(field).capture()))
    }

    pub fn check(&mut self, fields: &mut Fields<'_>, caption: &str, name: &'static str, label: &str, initial: bool) -> WidgetHandle<Checkbox> {
        fields.check_with(name, label, initial, |field| self.add(caption, widget(field).capture()))
    }

    pub fn slider(
        &mut self,
        fields: &mut Fields<'_>,
        caption: &str,
        name: &'static str,
        initial: f64,
        min: f64,
        max: f64,
        decimals: usize,
        unit: &str,
    ) -> (WidgetHandle<Slider>, WidgetHandle<TextField>) {
        fields.slider_number_with(name, initial, min, max, decimals, unit, |slider, field| self.add(caption, super::slider_rows::recipe(slider, field, 96.0)))
    }
}

/// Mount a real control into an already mounted compound body.
pub(in super::super) fn put<W: Widget + 'static>(tree: &mut WidgetTree, parent: NodeId, control: W, params: FlexParams) -> WidgetHandle<W> {
    mount(tree, parent, widget(control).with_flex(params).capture()).expect("ordinary compound form control")
}

impl Fields<'_> {
    pub fn text_with(
        &mut self,
        name: &'static str,
        initial: &str,
        required: bool,
        install: impl FnOnce(TextField) -> WidgetHandle<TextField>,
    ) -> WidgetHandle<TextField> {
        let key = self.register(name, Value::Text(initial.into()), Rule::Text { required });
        self.text_control_with(key, false, None, install)
    }

    pub fn text_in(&mut self, tree: &mut WidgetTree, parent: NodeId, name: &'static str, initial: &str, required: bool) -> WidgetHandle<TextField> {
        self.text_with(name, initial, required, |field| put(tree, parent, field, FlexParams::new(1.0, 1.0, 26.0)))
    }

    pub fn number_in(
        &mut self,
        tree: &mut WidgetTree,
        parent: NodeId,
        name: &'static str,
        initial: f64,
        min: f64,
        max: f64,
        decimals: usize,
        prefix: &str,
        unit: &str,
    ) -> WidgetHandle<TextField> {
        self.unit_number_with(name, initial, min, max, decimals, prefix, unit, |field| put(tree, parent, field, FlexParams::new(1.0, 1.0, 26.0)))
    }

    pub fn choice_in(&mut self, tree: &mut WidgetTree, parent: NodeId, name: &'static str, options: &[&str], initial: usize) -> WidgetHandle<ComboBox> {
        self.choice_with(name, options, initial, |field| put(tree, parent, field, FlexParams::new(1.0, 1.0, 26.0)))
    }

    pub fn check_in(&mut self, tree: &mut WidgetTree, parent: NodeId, name: &'static str, caption: &str, initial: bool) -> WidgetHandle<Checkbox> {
        self.check_with(name, caption, initial, |field| put(tree, parent, field, FlexParams::default()))
    }

    pub fn segments_in(
        &mut self,
        tree: &mut WidgetTree,
        parent: NodeId,
        name: &'static str,
        options: &[&str],
        initial: usize,
    ) -> WidgetHandle<SegmentedControl> {
        self.segments_with(name, options, initial, |field| put(tree, parent, field, FlexParams::new(1.0, 1.0, 26.0)))
    }
}
