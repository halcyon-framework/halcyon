//! Valid configurations and partial changes for the Wireframe vocabulary.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::document::Key;

/// The supplied value of a partial edit. An absent field leaves it in place.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Field<T> {
    /// Omit this property from the edit.
    #[default]
    Keep,
    /// Replace the authored value, including an explicit null for optional properties.
    Set(T),
}

impl<T> Field<T> {
    /// Whether this property was omitted.
    pub fn is_keep(&self) -> bool {
        matches!(self, Self::Keep)
    }

    pub(crate) fn apply(self, target: &mut T) {
        if let Self::Set(value) = self {
            *target = value;
        }
    }
}

impl<T: Serialize> Serialize for Field<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Keep => serializer.serialize_unit(),
            Self::Set(value) => value.serialize(serializer),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Field<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        T::deserialize(deserializer).map(Self::Set)
    }
}

/// An axis for Flex, SplitLayout and Divider.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Row,
    Column,
}

/// Cross-axis placement of Flex children.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AlignItems {
    Start,
    Center,
    End,
    Stretch,
}

/// Horizontal alignment of a multiline text block.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlignment {
    Left,
    Center,
    Right,
}

/// An ordinary Halcyon track style.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackStyle {
    Track,
    Bar,
    Pill,
    Radial,
}

/// Side of a slider's numeric field.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueSide {
    Left,
    Right,
}

/// An opaque sRGB color in 8-bit red, green and blue.
pub type Rgb = [u8; 3];

/// A displayed choice and its distinct authored value.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub label: String,
    pub value: String,
}

impl Choice {
    /// Create an option with independent display text and value.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// A segment of an ordinary SegmentedControl.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SegmentOption {
    pub label:   String,
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

/// A stable TabLayout slot key and its button title.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TabPanel {
    pub key:   SlotName,
    pub label: String,
}

/// A named content slot scoped to one widget.
pub type SlotName = String;

/// A schema property as displayed in the catalog and inspector.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Property {
    pub name:       &'static str,
    pub value_type: &'static str,
}

/// Complete insertion defaults and property names for one available kind.
#[derive(Clone, Debug, Serialize)]
pub struct CatalogEntry {
    pub kind:         WidgetKind,
    pub group:        &'static str,
    pub properties:   &'static [Property],
    pub default:      WidgetSpec,
    pub default_flex: crate::document::Placement,
}

macro_rules! properties {
    ($(
        $kind:ident ($spec:ident, $patch:ident) [$group:literal] {
            $($name:ident: $ty:ty = $default:expr),* $(,)?
        }
    )*) => {
        $(
            #[doc = concat!("Authored properties of `", stringify!($kind), "`.")]
            #[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
            #[serde(default, deny_unknown_fields)]
            pub struct $spec { $(pub $name: $ty,)* }

            impl Default for $spec {
                fn default() -> Self {
                    Self { $($name: $default,)* }
                }
            }

            #[doc = concat!("Partial property change for `", stringify!($kind), "`.")]
            #[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
            #[serde(default, deny_unknown_fields)]
            pub struct $patch {
                $(#[serde(skip_serializing_if = "Field::is_keep")] pub $name: Field<$ty>,)*
            }
        )*

        /// A construction kind understood by the editor and JSON protocol.
        #[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
        pub enum WidgetKind { $($kind,)* }

        /// The authored construction properties of a single control or compound.
        #[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
        #[serde(tag = "kind", content = "properties", deny_unknown_fields)]
        pub enum WidgetSpec { $($kind($spec),)* }

        /// A checked partial property change tied to a single construction kind.
        #[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
        #[serde(tag = "kind", content = "properties", deny_unknown_fields)]
        pub enum WidgetPatch { $($kind($patch),)* }

        impl WidgetKind {
            /// All insertable kinds in catalog order.
            pub const ALL: &'static [Self] = &[$(Self::$kind,)*];

            /// Exact JSON kind name.
            pub const fn name(self) -> &'static str {
                match self { $(Self::$kind => stringify!($kind),)* }
            }

            /// A valid, insertable set of authored defaults.
            pub fn defaults(self) -> WidgetSpec {
                match self { $(Self::$kind => WidgetSpec::$kind($spec::default()),)* }
            }

            /// Catalog group and schema of this kind.
            pub fn describe(self) -> CatalogEntry {
                let (group, properties) = match self {
                    $(Self::$kind => ($group, &[$(Property {
                        name: stringify!($name), value_type: stringify!($ty),
                    },)*] as &'static [Property]),)*
                };

                CatalogEntry {
                    kind: self,
                    group,
                    properties,
                    default: self.defaults(),
                    default_flex: crate::document::Placement::for_kind(self),
                }
            }
        }

        impl WidgetSpec {
            /// The configuration's concrete kind.
            pub const fn kind(&self) -> WidgetKind {
                match self { $(Self::$kind(_) => WidgetKind::$kind,)* }
            }
        }

        impl WidgetPatch {
            pub(crate) fn apply(self, spec: &mut WidgetSpec) -> bool {
                match (self, spec) {
                    $((Self::$kind(patch), WidgetSpec::$kind(target)) => {
                        let _ = (&patch, &target);
                        $(patch.$name.apply(&mut target.$name);)*
                        true
                    },)*
                    _ => false,
                }
            }
        }
    };
}

properties! {
    Flex(FlexOptions, FlexChanges) ["Layout"] {
        direction: Direction = Direction::Column, spacing: f32 = 8.0, align_items: AlignItems = AlignItems::Stretch,
    }
    Container(ContainerOptions, ContainerChanges) ["Layout"] { width: Option<f32> = None, height: Option<f32> = None }
    GroupBox(GroupBoxOptions, GroupBoxChanges) ["Layout"] { title: String = "Group".into() }
    Card(CardOptions, CardChanges) ["Layout"] { title: String = "Card".into(), radius: f32 = 10.0 }
    ScrollArea(ScrollOptions, ScrollChanges) ["Layout"] {}
    TabLayout(TabOptions, TabChanges) ["Layout"] {
        panels: Vec<TabPanel> = vec![TabPanel { key: "main".into(), label: "Main".into() }, TabPanel { key: "details".into(), label: "Details".into() }],
        selected: SlotName = "main".into(),
    }
    SplitLayout(SplitOptions, SplitChanges) ["Layout"] { direction: Direction = Direction::Row, ratio: f32 = 0.5 }
    FormSection(FormOptions, FormChanges) ["Layout"] { title: String = "Section".into(), description: Option<String> = None }
    WindowRegion(RegionOptions, RegionChanges) ["Layout"] {
        title: String = "Region".into(), width: Option<f32> = None, height: Option<f32> = None,
    }
    Button(ButtonOptions, ButtonChanges) ["Input"] { text: String = "Button".into() }
    ComboBox(ComboOptions, ComboChanges) ["Input"] {
        options: Vec<Choice> = vec![Choice::new("First", "first"), Choice::new("Second", "second")],
        label: Option<String> = None, value: Option<String> = None, allow_empty: bool = false,
        empty_label: String = "None".into(), default: Option<String> = None,
    }
    TextField(TextFieldOptions, TextFieldChanges) ["Input"] {
        placeholder: String = "Type here".into(), initial: String = String::new(),
    }
    TextArea(TextAreaOptions, TextAreaChanges) ["Input"] { initial: String = String::new() }
    Checkbox(CheckboxOptions, CheckboxChanges) ["Input"] { label: String = "Checkbox".into(), checked: bool = false }
    Switch(SwitchOptions, SwitchChanges) ["Input"] { label: String = "Switch".into(), on: bool = false }
    Slider(SliderOptions, SliderChanges) ["Input"] {
        min: f32 = 0.0, max: f32 = 100.0, value: f32 = 50.0, style: TrackStyle = TrackStyle::Track,
        show_value: bool = false, value_side: ValueSide = ValueSide::Right,
    }
    SpinBox(SpinBoxOptions, SpinBoxChanges) ["Input"] {
        min: i64 = 0, max: i64 = 100, step: i64 = 1, value: i64 = 0, label: String = String::new(),
    }
    RadioGroup(RadioOptions, RadioChanges) ["Input"] {
        options: Vec<Choice> = vec![Choice::new("First", "first"), Choice::new("Second", "second")],
        selected: Option<String> = Some("first".into()),
    }
    TimePicker(TimeOptions, TimeChanges) ["Input"] { hour: u8 = 9, minute: u8 = 0, second: u8 = 0, show_seconds: bool = false }
    DatePickerField(DateOptions, DateChanges) ["Input"] {}
    ColorPickerField(ColorOptions, ColorChanges) ["Input"] { color: Option<Rgb> = None }
    SegmentedControl(SegmentedOptions, SegmentedChanges) ["Input"] {
        options: Vec<SegmentOption> = vec![SegmentOption {label: "One".into(), enabled: true}, SegmentOption {label: "Two".into(), enabled: true}],
        selected: usize = 0,
    }
    RangeSlider(RangeOptions, RangeChanges) ["Input"] { min: f32 = 0.0, max: f32 = 100.0, low: f32 = 25.0, high: f32 = 75.0, label: String = String::new() }
    Label(LabelOptions, LabelChanges) ["Text"] {
        text: String = "Label".into(), size: Option<f32> = None, color: Option<Rgb> = None, target: Option<Key> = None,
    }
    SectionHeader(HeaderOptions, HeaderChanges) ["Text"] { text: String = "Heading".into(), secondary: Option<String> = None }
    AuxiliaryText(AuxiliaryOptions, AuxiliaryChanges) ["Text"] { text: String = "Additional information".into() }
    TextBlock(TextBlockOptions, TextBlockChanges) ["Text"] {
        text: String = "Text block".into(), font_size: Option<f32> = None, align: TextAlignment = TextAlignment::Left,
    }
    Divider(DividerOptions, DividerChanges) ["Layout"] { orientation: Direction = Direction::Row }
    FixedSpacer(SpacerOptions, SpacerChanges) ["Layout"] { height: f32 = 12.0 }
    FlexSpacer(FlexSpacerOptions, FlexSpacerChanges) ["Layout"] {}
    ProgressBar(ProgressOptions, ProgressChanges) ["Readouts"] { value: f32 = 0.5 }
    BusyIndicator(BusyOptions, BusyChanges) ["Readouts"] { label: String = "Working…".into() }
    Gauge(GaugeOptions, GaugeChanges) ["Readouts"] { value: f64 = 50.0, label: String = String::new(), min: f64 = 0.0, max: f64 = 100.0 }
    LinearGauge(LinearOptions, LinearChanges) ["Readouts"] {
        min: f64 = 0.0, max: f64 = 100.0, label: String = String::new(), value: f64 = 50.0,
    }
    Sparkline(SparkOptions, SparkChanges) ["Readouts"] { data: Vec<f64> = vec![1.0, 3.0, 2.0, 5.0, 4.0] }
}

impl WidgetKind {
    /// Whether this kind admits a Label's authored control reference.
    pub fn accepts_label_target(self) -> bool {
        matches!(
            self,
            Self::TextField
                | Self::TextArea
                | Self::Checkbox
                | Self::Switch
                | Self::Slider
                | Self::SpinBox
                | Self::TimePicker
                | Self::DatePickerField
                | Self::ColorPickerField
                | Self::SegmentedControl
                | Self::RangeSlider
                | Self::Button
                | Self::ComboBox
                | Self::RadioGroup
        )
    }
}

/// Return every constructible kind with its exact defaults.
pub fn catalog() -> Vec<CatalogEntry> {
    WidgetKind::ALL.iter().map(|kind| kind.describe()).collect()
}
