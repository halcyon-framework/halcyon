//! Leaf constructors and ordinary themed presentation for authored shells.

use halcyon::{
    core::{
        layout::{Alignment, Axis, Constraints, LayoutResult, Padding},
        math::{RectF, Size},
        paint::{Color, LAYER_CONTENT, RoundedCorners, TrackDisplayStyle},
        paragraph::TextAlign,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetTree},
    },
    model::{selection_resolver::OptionId, time_value::TimeValue},
    prelude::{Button, Flex, Label, WidgetInternalId},
    widgets::{
        auxiliary_text::AuxiliaryText,
        busy_indicator::BusyIndicator,
        checkbox::Checkbox,
        color_picker_field::ColorPickerField,
        combo_box::ComboBox,
        container::Container,
        date_picker_field::DatePickerField,
        divider::Divider,
        fixed_spacer::FixedSpacer,
        flex_spacer::FlexSpacer,
        gauge::{Gauge, GaugeConfig},
        linear_gauge::{LinearGauge, LinearGaugeConfig},
        progress_bar::ProgressBar,
        radio_group::{RadioGroupEvent, RadioId},
        radio_group_widget::{RadioGroup, RadioGroupId},
        range_slider::RangeSlider,
        section_header::SectionHeader,
        segmented_control::{Segment, SegmentedControl},
        slider::{Slider, ValueFieldSide},
        sparkline::Sparkline,
        spin_box::SpinBox,
        switch::Switch,
        text_block::TextBlock,
    },
};

use super::{
    LiveError,
    install::{Gap, MountedNode},
};
use crate::{
    catalog::{AlignItems, ComboOptions, Direction, FlexOptions, Rgb, TextAlignment, TrackStyle, ValueSide, WidgetSpec},
    document::Key,
};

pub(super) fn axis(direction: Direction) -> Axis {
    match direction {
        Direction::Row => Axis::Horizontal,
        Direction::Column => Axis::Vertical,
    }
}

pub(super) fn flex_style(options: &FlexOptions) -> Flex {
    let layout = match options.direction {
        Direction::Row => Flex::row(),
        Direction::Column => Flex::column(),
    };

    let alignment = match options.align_items {
        AlignItems::Start => Alignment::Start,
        AlignItems::Center => Alignment::Center,
        AlignItems::End => Alignment::End,
        AlignItems::Stretch => Alignment::Stretch,
    };
    layout.with_spacing(options.spacing).with_align_items(alignment)
}

pub(super) fn column() -> Flex {
    flex_style(&FlexOptions::default())
}

pub(super) fn color([red, green, blue]: Rgb) -> Color {
    Color::from_hex((u32::from(red) << 16) | (u32::from(green) << 8) | u32::from(blue))
}

pub(super) fn track(style: TrackStyle) -> TrackDisplayStyle {
    match style {
        TrackStyle::Track => TrackDisplayStyle::Track,
        TrackStyle::Bar => TrackDisplayStyle::Bar,
        TrackStyle::Pill => TrackDisplayStyle::Pill,
        TrackStyle::Radial => TrackDisplayStyle::Radial,
    }
}

pub(super) fn time(hour: u8, minute: u8, second: u8) -> TimeValue {
    TimeValue::new(hour, minute, Some(second))
}

pub(super) fn sized(width: Option<f32>, height: Option<f32>) -> Container {
    let mut widget = Container::empty();
    widget.fixed_width = width;
    widget.fixed_height = height;

    widget
}

pub(super) fn combo(options: &ComboOptions, key: &Key) -> Result<ComboBox, super::LiveError> {
    let mut entries = Vec::new();
    if options.allow_empty {
        entries.push((options.empty_label.clone(), String::new()));
    }
    entries.extend(options.options.iter().map(|option| (option.label.clone(), option.value.clone())));
    let selected = options
        .value
        .as_ref()
        .or(options.default.as_ref())
        .and_then(|value| entries.iter().position(|entry| &entry.1 == value))
        .or_else(|| (!options.allow_empty).then_some(0));
    let caption = entries[selected.unwrap_or(0)].0.clone();
    let mut control = ComboBox::simple_with_values(entries);
    control.set_text_input_enabled(false);
    control
        .set_display_selection(selected.map(|index| OptionId::from_raw(index as u64)), caption)
        .map_err(|error| super::LiveError::Construction {
            key:    key.clone(),
            reason: error.to_string(),
        })?;

    Ok(control)
}

pub(super) fn radio(options: &crate::catalog::RadioOptions) -> RadioGroup {
    let choices: Vec<_> = options
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| (RadioId(index as u32), option.label.as_str()))
        .collect();
    let mut radio = RadioGroup::with_labeled_options(RadioGroupId(0), &choices);

    if let Some(selected) = radio_index(options) {
        radio.on_semantic_event(RadioGroupEvent::Select(selected));
    }

    radio
}

pub(super) fn radio_index(options: &crate::catalog::RadioOptions) -> Option<RadioId> {
    let value = options.selected.as_ref()?;
    options
        .options
        .iter()
        .position(|choice| &choice.value == value)
        .map(|index| RadioId(index as u32))
}

pub(super) fn leaf(tree: &mut WidgetTree, gap: Gap<'_>, spec: &WidgetSpec) -> Result<MountedNode, LiveError> {
    match spec {
        WidgetSpec::Button(p) => gap.plain(tree, Button::with_text(&p.text)),
        WidgetSpec::Checkbox(p) => gap.plain(tree, Checkbox::checked(p.checked).with_label(&p.label)),
        WidgetSpec::Switch(p) => gap.plain(tree, Switch::on(p.on).with_label(&p.label)),
        WidgetSpec::Slider(p) => {
            let side = match p.value_side {
                ValueSide::Left => ValueFieldSide::Left,
                ValueSide::Right => ValueFieldSide::Right,
            };
            let mut slider = Slider::new(p.min, p.max)
                .with_value(p.value)
                .with_display_style(track(p.style))
                .with_value_field_side(side);
            if p.show_value {
                slider = slider.with_value_display();
            }

            gap.plain(tree, slider)
        }
        WidgetSpec::SpinBox(p) => gap.plain(
            tree,
            SpinBox::new()
                .with_min(p.min)
                .with_max(p.max)
                .with_step(p.step)
                .with_value(p.value)
                .with_label(&p.label),
        ),
        WidgetSpec::RadioGroup(p) => gap.plain(tree, radio(p)),
        WidgetSpec::Label(p) => {
            let mut label = Label::new(&p.text);
            if let Some(size) = p.size {
                label = label.with_size(size);
            }
            if let Some(rgb) = p.color {
                label = label.with_color(color(rgb));
            }

            gap.plain(tree, label)
        }
        WidgetSpec::ProgressBar(p) => gap.plain(tree, ProgressBar::new().with_value(p.value)),
        WidgetSpec::Divider(p) => gap.plain(
            tree,
            match p.orientation {
                Direction::Row => Divider::horizontal(),
                Direction::Column => Divider::vertical(),
            },
        ),
        WidgetSpec::FixedSpacer(p) => gap.plain(tree, FixedSpacer::vertical(p.height)),
        WidgetSpec::FlexSpacer(_) => gap.plain(tree, FlexSpacer::new()),
        WidgetSpec::SectionHeader(p) => {
            let mut header = SectionHeader::new(&p.text);
            if let Some(secondary) = &p.secondary {
                header = header.with_secondary(secondary);
            }

            gap.plain(tree, header)
        }
        WidgetSpec::AuxiliaryText(p) => gap.plain(tree, AuxiliaryText::new(&p.text)),
        WidgetSpec::TextBlock(p) => {
            let align = match p.align {
                TextAlignment::Left => TextAlign::Left,
                TextAlignment::Center => TextAlign::Center,
                TextAlignment::Right => TextAlign::Right,
            };
            let mut block = TextBlock::new(&p.text).with_align(align);
            if let Some(size) = p.font_size {
                block = block.with_size(size);
            }

            gap.plain(tree, block)
        }
        WidgetSpec::BusyIndicator(p) => gap.plain(tree, BusyIndicator::new().with_label(&p.label)),
        WidgetSpec::Gauge(p) => gap.plain(
            tree,
            Gauge::new()
                .with_config(GaugeConfig {
                    min: p.min,
                    max: p.max,
                    origin: p.min,
                    label: Some(p.label.clone()),
                    ..GaugeConfig::default()
                })
                .with_value(p.value),
        ),
        WidgetSpec::LinearGauge(p) => gap.plain(
            tree,
            LinearGauge::new(LinearGaugeConfig {
                min: p.min,
                max: p.max,
                origin: p.min,
                label: Some(p.label.clone()),
                ..LinearGaugeConfig::default()
            })
            .with_value(p.value),
        ),
        WidgetSpec::Sparkline(p) => gap.plain(tree, Sparkline::new().with_data(p.data.clone())),
        WidgetSpec::DatePickerField(_) => gap.plain(tree, DatePickerField::new()),
        WidgetSpec::ColorPickerField(p) => {
            let mut field = ColorPickerField::new();
            if let Some(rgb) = p.color {
                field = field.with_color(color(rgb));
            }

            gap.plain(tree, field)
        }
        WidgetSpec::SegmentedControl(p) => gap.plain(
            tree,
            SegmentedControl::new(
                p.options
                    .iter()
                    .map(|option| Segment::new(&option.label).with_enabled(option.enabled))
                    .collect(),
                p.selected,
            ),
        ),
        WidgetSpec::RangeSlider(p) => gap.plain(tree, RangeSlider::new(p.min, p.max, p.low, p.high).with_label(&p.label)),
        _ => unreachable!("compound kinds are installed with their slots"),
    }
}

pub(super) enum FrameSizing {
    Content(Axis),
    ScrollControl,
    ScrollArea,
}

// Some widgets fill an offered width or participate in scroll routing.
// A distinct layout item gives them ordinary allocations even in an unbounded row probe.
pub(super) struct ControlFrame {
    id:     WidgetInternalId,
    sizing: FrameSizing,
}

impl ControlFrame {
    pub fn new(sizing: FrameSizing) -> Self {
        Self {
            id: WidgetInternalId::new(),
            sizing,
        }
    }
}

impl WidgetDowncast for ControlFrame {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ControlFrame {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let [child] = children else {
            unreachable!("a control frame mounts one child")
        };
        let finite_max = |min: f32, max: f32, fallback: f32| if max.is_finite() { max } else { min.max(fallback) };
        let width = finite_max(constraints.min_width, constraints.max_width, 240.0);
        let offer = match self.sizing {
            FrameSizing::Content(Axis::Horizontal) => Constraints {
                max_width: width,
                ..constraints
            },
            FrameSizing::Content(Axis::Vertical) => Constraints {
                max_width: width,
                max_height: finite_max(constraints.min_height, constraints.max_height, 144.0),
                ..constraints
            },
            FrameSizing::ScrollControl => {
                Constraints::new(constraints.min_width, width, constraints.min_height, finite_max(constraints.min_height, constraints.max_height, 240.0))
            }
            FrameSizing::ScrollArea => Constraints::tight(Size::new(width, finite_max(constraints.min_height, constraints.max_height, 144.0))),
        };
        let result = cx.layout_child_full(*child, offer);
        cx.set_child_rect(*child, RectF::new(0.0, 0.0, result.size.width, result.size.height));

        let allocated = constraints.constrain(result.size);
        match self.sizing {
            FrameSizing::Content(_) => LayoutResult::new(allocated, result.content_size),
            _ => LayoutResult::fit(allocated),
        }
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn hit_testable(&self) -> bool {
        false
    }
}

// The Card delegates content layout to the ordinary Container. Its themed
// surface has no input behavior and never owns the authored child collection.
pub(super) struct CardSurface {
    pub container: Container,
    pub radius:    f32,
}

impl CardSurface {
    pub fn new(radius: f32) -> Self {
        let mut container = Container::empty();
        container.padding = Padding::all(12.0);

        Self { container, radius }
    }
}

impl WidgetDowncast for CardSurface {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for CardSurface {
    fn id(&self) -> WidgetInternalId {
        self.container.id()
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        self.container.layout(cx, constraints, children)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene
            .push_rounded_rect(rect, cx.theme.colors.surfaces.level2, RoundedCorners::uniform(self.radius), LAYER_CONTENT, None);
    }

    fn hit_testable(&self) -> bool {
        false
    }
}
