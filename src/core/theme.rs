mod graphite;

use crate::core::{
    appearance::ButtonMaterialPolicy,
    paint::{Color, ColorStop, GradientDef, GradientKind},
    style::StyleSpec,
};

// Density recipes supply configured logical dimensions to the existing
// widget layout owners.

/// Explicit preset for density-dependent geometry.
///
/// [`GeometrySpec::for_density`] combines this choice with the supplied
/// [`TypographySpec::line_height`]. [`Regular`](Self::Regular) is the default.
/// Density selection and UI scale have separate owners.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DensityMode {
    /// Dense preset. Stock Dark targets 22 logical units for controls.
    Compact,

    /// Default preset. Stock Dark targets 26 logical units for controls.
    #[default]
    Regular,

    /// Roomier preset. Stock Dark targets 30 logical units for controls.
    Comfortable,

    /// Explicit experimental preset with vertical control padding of 5 logical units
    /// and a nominal height of 30 at the default line height.
    Intermediate30,
}

/// Raw TextField geometry inputs in logical layout units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextFieldGeometry {
    /// Nominal field height.
    pub height: f32,

    /// Horizontal content padding on each side.
    pub padding_x: f32,

    /// Vertical content padding on each side.
    pub padding_y: f32,

    /// Corner radius of the field.
    pub radius: f32,

    /// Nominal extent of an input icon.
    pub icon_size: f32,

    /// Configured minimum hit extent used by the consuming field.
    pub min_hit_size: f32,
}

/// Raw Button geometry inputs in logical layout units.
///
/// The consuming Button retains its explicit instance configuration and layout
/// precedence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonGeometry {
    /// Nominal control height.
    pub height: f32,

    /// Horizontal content padding on each side.
    pub padding_x: f32,

    /// Vertical content padding on each side.
    pub padding_y: f32,

    /// Corner radius supplied to the Button appearance.
    pub radius: f32,
}

/// Stock Dark reserves vertical padding inside the declared control height.
#[derive(Clone, Copy)]
pub(crate) struct StockControlFit(f32);

impl StockControlFit {
    pub(crate) fn natural_height(self, content: f32) -> f32 {
        self.0.max(content)
    }

    pub(crate) fn inset(self, allocated: f32, content: f32) -> f32 {
        (allocated - content).max(0.0) * 0.5
    }
}

/// Raw indicator, checkmark and label geometry for Checkbox.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CheckboxGeometry {
    /// Nominal width and height of the indicator.
    pub size: f32,

    /// Indicator corner radius.
    pub radius: f32,

    /// Width of the indicator border.
    pub border_thickness: f32,

    /// Width of the focus ring stroke.
    pub focus_ring_thickness: f32,

    /// Spacing between the indicator and its focus ring.
    pub focus_ring_padding: f32,

    /// Inset of the checkmark within the indicator.
    pub checkmark_inset: f32,

    /// Width of the checkmark stroke.
    pub checkmark_thickness: f32,

    /// Horizontal fraction of the checkmark span used to locate its lower joint.
    pub checkmark_leg_ratio: f32,

    /// Horizontal gap from the indicator to a Checkbox or RadioButton label.
    pub label_gap: f32,
}

/// Raw nominal icon extents in logical layout units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconGeometry {
    /// Small icon extent.
    pub size_small: f32,

    /// Regular icon extent.
    pub size_regular: f32,

    /// Large icon extent.
    pub size_large: f32,
}

/// Raw preferred extents for command and action palettes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaletteGeometry {
    /// Preferred palette width in logical units.
    pub width: f32,

    /// Preferred palette height in logical units.
    pub height: f32,
}

/// Raw TextArea sizing input in logical layout units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextAreaGeometry {
    /// Configured minimum height.
    pub min_height: f32,
}

/// Raw ComboBox affordance and corner geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComboBoxGeometry {
    /// Width reserved for the dropdown affordance.
    pub affordance_width: f32,

    /// Corner radius of the trigger field.
    pub radius: f32,
}

/// Raw Switch track, thumb and label dimensions in logical units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchGeometry {
    /// Nominal track width.
    pub track_width: f32,

    /// Nominal track height.
    pub track_height: f32,

    /// Diameter of the moving thumb.
    pub thumb_diameter: f32,

    /// Thumb inset within the track.
    pub thumb_inset: f32,

    /// Width of the track border.
    pub border_thickness: f32,

    /// Horizontal gap between the track and its label.
    pub label_gap: f32,
}

/// Raw Slider track, thumb and value-label geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderGeometry {
    /// Nominal track length.
    pub track_length: f32,

    /// Thickness of the track.
    pub track_thickness: f32,

    /// Diameter of the thumb.
    pub thumb_diameter: f32,

    /// Border stroke width.
    pub border_thickness: f32,

    /// Horizontal gap between the slider and its value label.
    pub label_gap: f32,
}

/// Raw ProgressBar track and label geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProgressBarGeometry {
    /// Nominal track length.
    pub track_length: f32,

    /// Thickness of the track.
    pub track_thickness: f32,

    /// Width of the track border.
    pub border_thickness: f32,

    /// Track corner radius.
    pub radius: f32,

    /// Horizontal gap between the track and its label.
    pub label_gap: f32,
}

/// Raw BusyIndicator track geometry and indicator fraction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BusyIndicatorGeometry {
    /// Nominal track length.
    pub track_length: f32,

    /// Thickness of the track.
    pub track_thickness: f32,

    /// Width of the track border.
    pub border_thickness: f32,

    /// Track corner radius.
    pub radius: f32,

    /// Fraction of the track length occupied by the sliding indicator.
    /// This field stores the supplied value without range validation.
    pub indicator_ratio: f32,

    /// Horizontal gap between the track and its label.
    pub label_gap: f32,
}

/// Raw SpinBox value-region, step-button and label geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpinBoxGeometry {
    /// Nominal control height.
    pub height: f32,

    /// Width of the numeric value region.
    pub value_width: f32,

    /// Width of a step-button compartment.
    pub button_width: f32,

    /// Width of the control border.
    pub border_thickness: f32,

    /// Control corner radius.
    pub radius: f32,

    /// Horizontal gap between the control and its label.
    pub label_gap: f32,
}

/// Raw Divider stroke geometry in logical units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DividerGeometry {
    /// Divider stroke width.
    pub thickness: f32,
}

/// Raw dimensions for the color picker, popup and trigger swatch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorPickerGeometry {
    /// Side length of the saturation/value square.
    pub sv_size: f32,

    /// Height of the hue strip.
    pub hue_strip_height: f32,

    /// Gap between the saturation/value square and hue strip.
    pub strip_gap: f32,

    /// Width of the hexadecimal input field inside the picker.
    pub hex_field_width: f32,

    /// Height of the ColorPickerField trigger swatch.
    pub swatch_height: f32,

    /// Width of the trigger swatch.
    pub swatch_width: f32,

    /// Corner radius for the saturation/value square and hue strip.
    pub radius: f32,

    /// Corner radius for the trigger swatch.
    pub swatch_radius: f32,

    /// Padding around the picker contents inside the popup.
    pub popup_padding: f32,
}

/// Raw SegmentedControl sizing and separator geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentedControlGeometry {
    /// Nominal control height.
    pub height: f32,

    /// Minimum segment width before accommodating wider content.
    pub min_segment_width: f32,

    /// Horizontal padding inside each segment.
    pub padding_x: f32,

    /// Corner radius of the outer bar.
    pub radius: f32,

    /// Width of the separators between segments.
    pub separator_width: f32,
}

/// Raw geometry for the time columns, trigger and popup.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimePickerGeometry {
    /// Width of each hour or minute column.
    pub column_width: f32,

    /// Height offered to each time column.
    pub column_height: f32,

    /// Width of the AM/PM column.
    pub ampm_width: f32,

    /// Width reserved for the colon separator.
    pub separator_width: f32,

    /// Corner radius of the picker background.
    pub radius: f32,

    /// Height of the trigger field.
    pub field_height: f32,

    /// Horizontal padding inside the trigger field.
    pub field_padding_x: f32,

    /// Padding around the picker inside its popup.
    pub popup_padding: f32,
}

/// Raw bar and edge-handle dimensions for TrackBar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackBarGeometry {
    /// Vertical extent of the bar.
    pub bar_height: f32,

    /// Logical width of the edge handle's hit zone.
    pub handle_hit_width: f32,

    /// Width of the visible grab indicator.
    pub handle_visual_width: f32,

    /// Corner radius of the bar.
    pub radius: f32,
}

/// Raw TagInput chip, popup-indicator and field geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TagInputGeometry {
    /// Nominal height of a value chip.
    pub chip_height: f32,

    /// Horizontal padding inside a chip.
    pub chip_padding_x: f32,

    /// Spacing between chips.
    pub chip_gap: f32,

    /// Corner radius of a chip.
    pub chip_radius: f32,

    /// Nominal extent of the chip close mark.
    pub chip_close_size: f32,

    /// Extent of a popup item's selection indicator.
    pub checkbox_size: f32,

    /// Gap between the popup selection indicator and item text.
    pub checkbox_gap: f32,

    /// Maximum visible item-row count configured for the popup.
    pub popup_max_visible_rows: usize,

    /// Corner radius of the input field.
    pub radius: f32,
}

/// Configured geometry inputs for the framework's ordinary widgets.
///
/// Dimensions are raw logical layout values. [`Self::for_density`] supplies the
/// four current presets. Consumers retain constraint handling, explicit instance
/// precedence and the existing layout and invalidation responsibilities.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeometrySpec {
    /// TextField sizing, padding and icon inputs.
    pub text_field: TextFieldGeometry,

    /// Button sizing, padding and corner inputs.
    pub button: ButtonGeometry,

    /// Checkbox indicator, mark and label inputs.
    pub checkbox: CheckboxGeometry,

    /// Nominal small, regular and large icon extents.
    pub icon: IconGeometry,

    /// Preferred command and action palette extents.
    pub palette: PaletteGeometry,

    /// TextArea minimum sizing input.
    pub text_area: TextAreaGeometry,

    /// ComboBox trigger affordance and corner inputs.
    pub combo_box: ComboBoxGeometry,

    /// Switch track, thumb and label inputs.
    pub switch: SwitchGeometry,

    /// Slider track, thumb and value-label inputs.
    pub slider: SliderGeometry,

    /// ProgressBar track and label inputs.
    pub progress_bar: ProgressBarGeometry,

    /// BusyIndicator track and moving-segment inputs.
    pub busy_indicator: BusyIndicatorGeometry,

    /// SpinBox value region, step compartments and label inputs.
    pub spin_box: SpinBoxGeometry,

    /// Divider stroke input.
    pub divider: DividerGeometry,

    /// Color picker content, popup and swatch inputs.
    pub color_picker: ColorPickerGeometry,

    /// SegmentedControl sizing and separator inputs.
    pub segmented_control: SegmentedControlGeometry,

    /// Time columns, trigger and popup inputs.
    pub time_picker: TimePickerGeometry,

    /// TagInput chip, popup-indicator and field inputs.
    pub tag_input: TagInputGeometry,

    /// TrackBar bar and edge-handle inputs.
    pub track_bar: TrackBarGeometry,

    /// ScrollArea content padding under `INV-ROOT-INSET-CONTRACT`.
    ///
    /// Scrollbars retain the full container rectangle. Other roots and containers
    /// keep their ordinary allocation and padding without applying this token.
    pub root_inset: f32,
}

impl GeometrySpec {
    /// Construct the preset geometry from the supplied line-height value.
    ///
    /// TextField height and minimum hit size, Button height, SpinBox height and
    /// ColorPicker swatch height use each preset's vertical padding in this formula.
    /// ```text
    /// control_height = ceil(line_height + 2 * padding_y)
    /// ```
    ///
    /// With the default line height of 20, the current nominal values are
    ///
    /// | Preset | Vertical padding | Derived height |
    /// | --- | ---: | ---: |
    /// | Compact | 2 | 24 |
    /// | Regular | 4 | 28 |
    /// | Comfortable | 6 | 32 |
    /// | Intermediate30 | 5 | 30 |
    ///
    /// Callers and consuming text owners must provide a line height and actual
    /// control bounds that contain the shaped font metrics and padding.
    /// ```text
    /// control_height >= ascent + descent + 2 * padding_y
    /// ```
    ///
    /// This factory reads only [`TypographySpec::line_height`] and performs no font
    /// measurement or input validation. The other recipe entries retain their fixed
    /// values. Actual glyph placement uses the text owner's measured ascent and
    /// descent. Theme publication and invalidation use their existing owners.
    pub fn for_density(d: DensityMode, typography: &TypographySpec) -> Self {
        let line_height = typography.line_height;

        match d {
            DensityMode::Compact => {
                let padding_y = 2.0;
                let control_height = (line_height + 2.0 * padding_y).ceil();

                Self {
                    text_field:        TextFieldGeometry {
                        height: control_height,
                        padding_x: 3.0, // Was 4.0
                        padding_y,
                        radius: 2.0, // Restrained desktop input corners
                        icon_size: 14.0,
                        min_hit_size: control_height,
                    },
                    button:            ButtonGeometry {
                        height: control_height,
                        padding_x: 6.0, // SPEC-HAL-094: P-S
                        padding_y,
                        radius: 0.0, // SPEC-HAL-093 v3: R-0 for all controls
                    },
                    checkbox:          CheckboxGeometry {
                        size:                 16.0,
                        radius:               0.0,
                        border_thickness:     1.0,
                        focus_ring_thickness: 2.0,
                        focus_ring_padding:   2.0,
                        checkmark_inset:      3.5,
                        checkmark_thickness:  2.0,
                        checkmark_leg_ratio:  0.5,
                        label_gap:            6.0,
                    },
                    icon:              IconGeometry {
                        size_small:   12.0,
                        size_regular: 14.0,
                        size_large:   18.0,
                    },
                    palette:           PaletteGeometry { width: 600.0, height: 400.0 },
                    text_area:         TextAreaGeometry { min_height: 100.0 },
                    combo_box:         ComboBoxGeometry {
                        affordance_width: 20.0,
                        radius:           2.0, // Same default corner as editable fields
                    },
                    switch:            SwitchGeometry {
                        track_width:      32.0, // Was 28.0
                        track_height:     18.0, // Was 14.0 — matches checkbox visual mass
                        thumb_diameter:   14.0, // Was 10.0 — proportional to larger track
                        thumb_inset:      2.0,
                        border_thickness: 1.0,
                        label_gap:        6.0,
                    },
                    slider:            SliderGeometry {
                        track_length:     120.0,
                        track_thickness:  4.0,
                        thumb_diameter:   12.0,
                        border_thickness: 1.0,
                        label_gap:        6.0,
                    },
                    progress_bar:      ProgressBarGeometry {
                        track_length:     120.0,
                        track_thickness:  10.0,
                        border_thickness: 1.0,
                        radius:           2.0,
                        label_gap:        6.0,
                    },
                    busy_indicator:    BusyIndicatorGeometry {
                        track_length:     120.0,
                        track_thickness:  4.0,
                        border_thickness: 1.0,
                        radius:           2.0,
                        indicator_ratio:  0.3,
                        label_gap:        6.0,
                    },
                    spin_box:          SpinBoxGeometry {
                        height:           control_height,
                        value_width:      40.0,
                        button_width:     20.0,
                        border_thickness: 1.0,
                        radius:           0.0, // SPEC-HAL-093 v3: R-0 for all controls
                        label_gap:        6.0,
                    },
                    divider:           DividerGeometry { thickness: 1.0 },
                    color_picker:      ColorPickerGeometry {
                        sv_size:          180.0,
                        hue_strip_height: 12.0,
                        strip_gap:        6.0,
                        hex_field_width:  80.0,
                        swatch_height:    control_height,
                        swatch_width:     32.0,
                        radius:           2.0,
                        swatch_radius:    2.0,
                        popup_padding:    8.0,
                    },
                    segmented_control: SegmentedControlGeometry {
                        height:            24.0,
                        min_segment_width: 48.0,
                        padding_x:         8.0,
                        radius:            2.0,
                        separator_width:   1.0,
                    },
                    time_picker:       TimePickerGeometry {
                        column_width:    24.0,
                        column_height:   24.0,
                        ampm_width:      24.0,
                        separator_width: 6.0,
                        radius:          2.0,
                        field_height:    24.0,
                        field_padding_x: 6.0,
                        popup_padding:   6.0,
                    },
                    tag_input:         TagInputGeometry {
                        chip_height:            18.0,
                        chip_padding_x:         4.0,
                        chip_gap:               3.0,
                        chip_radius:            3.0,
                        chip_close_size:        10.0,
                        checkbox_size:          12.0,
                        checkbox_gap:           6.0,
                        popup_max_visible_rows: 8,
                        radius:                 3.0,
                    },
                    track_bar:         TrackBarGeometry {
                        bar_height:          16.0,
                        handle_hit_width:    8.0,
                        handle_visual_width: 3.0,
                        radius:              2.0,
                    },
                    root_inset:        8.0, // SPEC-HAL-090 edge padding via ScrollArea
                }
            }
            DensityMode::Regular => {
                let padding_y = 4.0;
                let control_height = (line_height + 2.0 * padding_y).ceil();

                Self {
                    text_field:        TextFieldGeometry {
                        height: control_height,
                        padding_x: 6.0,
                        padding_y,
                        radius: 2.0, // SPEC-HAL-094: R-XS
                        icon_size: 16.0,
                        min_hit_size: control_height,
                    },
                    button:            ButtonGeometry {
                        height: control_height,
                        padding_x: 6.0, // SPEC-HAL-094: P-S
                        padding_y,
                        radius: 0.0, // SPEC-HAL-093 v3: R-0 for all controls
                    },
                    checkbox:          CheckboxGeometry {
                        size:                 16.0,
                        radius:               0.0,
                        border_thickness:     1.0,
                        focus_ring_thickness: 2.0,
                        focus_ring_padding:   2.0,
                        checkmark_inset:      4.0,
                        checkmark_thickness:  2.0,
                        checkmark_leg_ratio:  0.5,
                        label_gap:            8.0,
                    },
                    icon:              IconGeometry {
                        size_small:   14.0,
                        size_regular: 16.0,
                        size_large:   20.0,
                    },
                    palette:           PaletteGeometry { width: 600.0, height: 400.0 },
                    text_area:         TextAreaGeometry { min_height: 100.0 },
                    combo_box:         ComboBoxGeometry {
                        affordance_width: 24.0,
                        radius:           2.0,
                    },
                    switch:            SwitchGeometry {
                        track_width:      38.0, // Was 34.0
                        track_height:     18.0, // Was 16.0 — matches checkbox visual mass
                        thumb_diameter:   14.0, // Was 12.0 — proportional to larger track
                        thumb_inset:      2.0,
                        border_thickness: 1.0,
                        label_gap:        8.0,
                    },
                    slider:            SliderGeometry {
                        track_length:     150.0,
                        track_thickness:  4.0,
                        thumb_diameter:   14.0,
                        border_thickness: 1.0,
                        label_gap:        8.0,
                    },
                    progress_bar:      ProgressBarGeometry {
                        track_length:     150.0,
                        track_thickness:  12.0,
                        border_thickness: 1.0,
                        radius:           2.0,
                        label_gap:        8.0,
                    },
                    busy_indicator:    BusyIndicatorGeometry {
                        track_length:     150.0,
                        track_thickness:  4.0,
                        border_thickness: 1.0,
                        radius:           2.0,
                        indicator_ratio:  0.3,
                        label_gap:        8.0,
                    },
                    spin_box:          SpinBoxGeometry {
                        height:           control_height,
                        value_width:      48.0,
                        button_width:     24.0,
                        border_thickness: 1.0,
                        radius:           2.0,
                        label_gap:        8.0,
                    },
                    divider:           DividerGeometry { thickness: 1.0 },
                    color_picker:      ColorPickerGeometry {
                        sv_size:          200.0,
                        hue_strip_height: 14.0,
                        strip_gap:        8.0,
                        hex_field_width:  88.0,
                        swatch_height:    control_height,
                        swatch_width:     36.0,
                        radius:           2.0,
                        swatch_radius:    2.0,
                        popup_padding:    10.0,
                    },
                    segmented_control: SegmentedControlGeometry {
                        height:            28.0,
                        min_segment_width: 56.0,
                        padding_x:         10.0,
                        radius:            2.0,
                        separator_width:   1.0,
                    },
                    time_picker:       TimePickerGeometry {
                        column_width:    28.0,
                        column_height:   28.0,
                        ampm_width:      28.0,
                        separator_width: 8.0,
                        radius:          2.0,
                        field_height:    28.0,
                        field_padding_x: 8.0,
                        popup_padding:   8.0,
                    },
                    tag_input:         TagInputGeometry {
                        chip_height:            20.0,
                        chip_padding_x:         5.0,
                        chip_gap:               4.0,
                        chip_radius:            4.0,
                        chip_close_size:        12.0,
                        checkbox_size:          14.0,
                        checkbox_gap:           6.0,
                        popup_max_visible_rows: 8,
                        radius:                 4.0,
                    },
                    track_bar:         TrackBarGeometry {
                        bar_height:          20.0,
                        handle_hit_width:    10.0,
                        handle_visual_width: 3.0,
                        radius:              2.0,
                    },
                    root_inset:        10.0, // SPEC-HAL-090 edge padding via ScrollArea
                }
            }
            DensityMode::Comfortable => {
                let padding_y = 6.0;
                let control_height = (line_height + 2.0 * padding_y).ceil();

                Self {
                    text_field:        TextFieldGeometry {
                        height: control_height,
                        padding_x: 8.0,
                        padding_y,
                        radius: 2.0, // Tightened: barely perceptible rounding
                        icon_size: 18.0,
                        min_hit_size: control_height,
                    },
                    button:            ButtonGeometry {
                        height: control_height,
                        padding_x: 16.0,
                        padding_y,
                        radius: 0.0, // SPEC-HAL-093 v3: R-0 for all controls
                    },
                    checkbox:          CheckboxGeometry {
                        size:                 18.0,
                        radius:               2.0,
                        border_thickness:     1.0,
                        focus_ring_thickness: 2.0,
                        focus_ring_padding:   2.0,
                        checkmark_inset:      4.5,
                        checkmark_thickness:  3.0,
                        checkmark_leg_ratio:  0.5,
                        label_gap:            8.0,
                    },
                    icon:              IconGeometry {
                        size_small:   16.0,
                        size_regular: 18.0,
                        size_large:   24.0,
                    },
                    palette:           PaletteGeometry { width: 600.0, height: 400.0 },
                    text_area:         TextAreaGeometry { min_height: 100.0 },
                    combo_box:         ComboBoxGeometry {
                        affordance_width: 28.0,
                        radius:           2.0,
                    },
                    switch:            SwitchGeometry {
                        track_width:      44.0, // Was 40.0
                        track_height:     22.0, // Was 20.0 — matches checkbox visual mass
                        thumb_diameter:   18.0, // Was 16.0 — proportional to larger track
                        thumb_inset:      2.0,
                        border_thickness: 1.0,
                        label_gap:        8.0,
                    },
                    slider:            SliderGeometry {
                        track_length:     180.0,
                        track_thickness:  6.0,
                        thumb_diameter:   18.0,
                        border_thickness: 1.0,
                        label_gap:        8.0,
                    },
                    progress_bar:      ProgressBarGeometry {
                        track_length:     180.0,
                        track_thickness:  16.0,
                        border_thickness: 1.0,
                        radius:           3.0,
                        label_gap:        8.0,
                    },
                    busy_indicator:    BusyIndicatorGeometry {
                        track_length:     180.0,
                        track_thickness:  6.0,
                        border_thickness: 1.0,
                        radius:           3.0,
                        indicator_ratio:  0.3,
                        label_gap:        8.0,
                    },
                    spin_box:          SpinBoxGeometry {
                        height:           control_height,
                        value_width:      56.0,
                        button_width:     28.0,
                        border_thickness: 1.0,
                        radius:           2.0,
                        label_gap:        8.0,
                    },
                    divider:           DividerGeometry { thickness: 1.0 },
                    color_picker:      ColorPickerGeometry {
                        sv_size:          220.0,
                        hue_strip_height: 16.0,
                        strip_gap:        10.0,
                        hex_field_width:  96.0,
                        swatch_height:    control_height,
                        swatch_width:     40.0,
                        radius:           3.0,
                        swatch_radius:    3.0,
                        popup_padding:    12.0,
                    },
                    segmented_control: SegmentedControlGeometry {
                        height:            32.0,
                        min_segment_width: 64.0,
                        padding_x:         12.0,
                        radius:            3.0,
                        separator_width:   1.0,
                    },
                    time_picker:       TimePickerGeometry {
                        column_width:    32.0,
                        column_height:   32.0,
                        ampm_width:      32.0,
                        separator_width: 10.0,
                        radius:          3.0,
                        field_height:    32.0,
                        field_padding_x: 10.0,
                        popup_padding:   8.0,
                    },
                    tag_input:         TagInputGeometry {
                        chip_height:            22.0,
                        chip_padding_x:         7.0,
                        chip_gap:               4.0,
                        chip_radius:            4.0,
                        chip_close_size:        14.0,
                        checkbox_size:          16.0,
                        checkbox_gap:           8.0,
                        popup_max_visible_rows: 10,
                        radius:                 4.0,
                    },
                    track_bar:         TrackBarGeometry {
                        bar_height:          24.0,
                        handle_hit_width:    12.0,
                        handle_visual_width: 4.0,
                        radius:              3.0,
                    },
                    root_inset:        12.0, // SPEC-HAL-090 edge padding via ScrollArea
                }
            }
            DensityMode::Intermediate30 => {
                let padding_y = 5.0;
                let control_height = (line_height + 2.0 * padding_y).ceil();

                Self {
                    text_field:        TextFieldGeometry {
                        height: control_height,
                        padding_x: 7.0,
                        padding_y,
                        radius: 2.0,
                        icon_size: 17.0,
                        min_hit_size: control_height,
                    },
                    button:            ButtonGeometry {
                        height: control_height,
                        padding_x: 11.0,
                        padding_y,
                        radius: 0.0,
                    },
                    checkbox:          CheckboxGeometry {
                        size:                 17.0,
                        radius:               1.0,
                        border_thickness:     1.0,
                        focus_ring_thickness: 2.0,
                        focus_ring_padding:   2.0,
                        checkmark_inset:      4.25,
                        checkmark_thickness:  2.5,
                        checkmark_leg_ratio:  0.5,
                        label_gap:            8.0,
                    },
                    icon:              IconGeometry {
                        size_small:   15.0,
                        size_regular: 17.0,
                        size_large:   22.0,
                    },
                    palette:           PaletteGeometry { width: 600.0, height: 400.0 },
                    text_area:         TextAreaGeometry { min_height: 100.0 },
                    combo_box:         ComboBoxGeometry {
                        affordance_width: 26.0,
                        radius:           2.0,
                    },
                    switch:            SwitchGeometry {
                        track_width:      41.0,
                        track_height:     20.0,
                        thumb_diameter:   16.0,
                        thumb_inset:      2.0,
                        border_thickness: 1.0,
                        label_gap:        8.0,
                    },
                    slider:            SliderGeometry {
                        track_length:     165.0,
                        track_thickness:  5.0,
                        thumb_diameter:   16.0,
                        border_thickness: 1.0,
                        label_gap:        8.0,
                    },
                    progress_bar:      ProgressBarGeometry {
                        track_length:     165.0,
                        track_thickness:  14.0,
                        border_thickness: 1.0,
                        radius:           2.5,
                        label_gap:        8.0,
                    },
                    busy_indicator:    BusyIndicatorGeometry {
                        track_length:     165.0,
                        track_thickness:  5.0,
                        border_thickness: 1.0,
                        radius:           2.5,
                        indicator_ratio:  0.3,
                        label_gap:        8.0,
                    },
                    spin_box:          SpinBoxGeometry {
                        height:           control_height,
                        value_width:      52.0,
                        button_width:     26.0,
                        border_thickness: 1.0,
                        radius:           2.0,
                        label_gap:        8.0,
                    },
                    divider:           DividerGeometry { thickness: 1.0 },
                    color_picker:      ColorPickerGeometry {
                        sv_size:          210.0,
                        hue_strip_height: 15.0,
                        strip_gap:        9.0,
                        hex_field_width:  92.0,
                        swatch_height:    control_height,
                        swatch_width:     38.0,
                        radius:           2.5,
                        swatch_radius:    2.5,
                        popup_padding:    11.0,
                    },
                    segmented_control: SegmentedControlGeometry {
                        height:            30.0,
                        min_segment_width: 60.0,
                        padding_x:         11.0,
                        radius:            2.5,
                        separator_width:   1.0,
                    },
                    time_picker:       TimePickerGeometry {
                        column_width:    30.0,
                        column_height:   30.0,
                        ampm_width:      30.0,
                        separator_width: 9.0,
                        radius:          2.5,
                        field_height:    30.0,
                        field_padding_x: 9.0,
                        popup_padding:   8.0,
                    },
                    tag_input:         TagInputGeometry {
                        chip_height:            21.0,
                        chip_padding_x:         6.0,
                        chip_gap:               4.0,
                        chip_radius:            4.0,
                        chip_close_size:        13.0,
                        checkbox_size:          15.0,
                        checkbox_gap:           7.0,
                        popup_max_visible_rows: 9,
                        radius:                 4.0,
                    },
                    track_bar:         TrackBarGeometry {
                        bar_height:          22.0,
                        handle_hit_width:    11.0,
                        handle_visual_width: 3.5,
                        radius:              2.5,
                    },
                    root_inset:        11.0,
                }
            }
        }
    }
}

/// Raw typography and editing-paint inputs supplied by a Theme.
///
/// Font measurement, shaping, bounded text placement, caret and selection geometry
/// remain with their existing consumers. Fields store their configured values
/// without validation here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypographySpec {
    /// Default size for ordinary text and surrounding captions.
    pub font_size: f32,

    /// Size for editable values. Surrounding captions use [`Self::font_size`].
    pub input_font_size: f32,

    /// Configured line-box height used for spacing and nominal control sizing.
    /// Bounded controls place glyphs using measured font metrics.
    pub line_height: f32,

    /// Signed logical offset for metric-based control text placement, positive downward.
    ///
    /// Defaults to `0.0` on wasm32 and `-1.0` on native targets. Editable consumers
    /// keep caret and selection paint on their existing shared placement anchor.
    /// The renderer's raster-only optical adjustment has separate ownership.
    pub baseline_offset: f32,

    /// Configured alpha for placeholder text.
    /// The stock editor recipe uses alpha `0.90` while this value and the muted text
    /// color equal their stock defaults.
    pub placeholder_opacity: f32,

    /// Width of an editor caret in logical units.
    pub caret_thickness: f32,

    /// Visibility margin used to keep the caret away from a scroll viewport edge.
    pub caret_margin: f32,

    /// Vertical offset applied by the text-selection paint owner.
    pub selection_y_offset: f32,

    /// Visible selection width used for an empty line.
    pub empty_line_selection_width: f32,

    /// Alpha supplied for the text-selection highlight.
    pub selection_alpha: f32,
}

impl Default for TypographySpec {
    /// Return stock text sizes and editor-paint inputs.
    ///
    /// Ordinary text uses size 13, editable values use 14, and line height is 20.
    /// The signed baseline offset is 0 on wasm32 and -1 on native targets.
    fn default() -> Self {
        Self {
            font_size:                  13.0, // T-M token (SPEC-HAL-092 §4)
            input_font_size:            14.0,
            line_height:                20.0, // 5×4U grid (SPEC-HAL-092 §3)
            // SPEC-HAL-092A §12: bounded-control baseline placement.
            baseline_offset:            if cfg!(target_arch = "wasm32") { 0.0 } else { -1.0 },
            placeholder_opacity:        0.45,
            caret_thickness:            1.5,
            caret_margin:               4.0,
            selection_y_offset:         1.5,
            empty_line_selection_width: 4.0,
            selection_alpha:            0.35,
        }
    }
}

/// Raw colors for the application chrome, canvas and layered surfaces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceColors {
    /// Window frame, title bar and toolbar surface color.
    pub chrome: Color,

    /// Main application canvas color.
    pub base0: Color,

    /// Content surface color for inputs, lists and data regions.
    pub content: Color,

    /// Panel, sidebar and inspector surface color.
    pub level1: Color,

    /// Surface color available for hover, selection and elevation treatments.
    pub level2: Color,

    /// Floating popup, tooltip and overlay surface color.
    pub level3: Color,

    /// Elevated card or container surface color.
    pub card: Color,
}

/// Raw text colors grouped by semantic role.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextColors {
    /// Primary text, data and label color.
    pub primary: Color,

    /// Secondary text, hints and metadata color.
    pub secondary: Color,

    /// Muted text and placeholder color.
    pub muted: Color,

    /// Text color intended for contrasting accent-backed content.
    pub inverse: Color,
}

/// Raw icon colors grouped by presentation role.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconColors {
    /// Default icon color.
    pub primary: Color,

    /// De-emphasized icon color.
    pub secondary: Color,

    /// Muted icon color.
    pub muted: Color,

    /// Accent color for active or selected icons.
    pub accent: Color,

    /// Base color for folder icons.
    pub folder: Color,

    /// Base color for file icons.
    pub file: Color,
}

/// Raw perimeter, separator and sculpted-edge colors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorderColors {
    /// Subtle separator or inactive perimeter color.
    pub subtle: Color,

    /// Default perimeter color.
    pub default: Color,

    /// Emphasized perimeter color.
    pub strong: Color,

    /// Color available to qualified focus-cue consumers.
    pub focus: Color,

    /// Light side of a sculpted edge.
    pub highlight: Color,

    /// Dark side of a sculpted edge.
    pub shadow: Color,
}

/// Raw accent colors for action and selection presentation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AccentColors {
    /// Primary accent for actions and active selections.
    pub primary: Color,

    /// Accent for hovered primary actions.
    pub hover: Color,

    /// Muted accent value.
    pub muted: Color,

    /// Accent-tinted surface for selected regions.
    pub background: Color,
}

/// Raw colors for consumer-owned semantic state presentation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SemanticColors {
    /// Color for success or valid-state presentation.
    pub success: Color,

    /// Color for caution or threshold presentation.
    pub warning: Color,

    /// Color for errors and invalid-state presentation.
    pub error: Color,

    /// Color for informational presentation.
    pub info: Color,
}

/// Raw colors for scrollbar track and thumb presentation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollbarColors {
    /// Scrollbar track color.
    pub track: Color,

    /// Resting thumb color.
    pub thumb: Color,

    /// Hovered thumb color.
    pub thumb_hover: Color,
}

/// Raw face, perimeter and text colors for ordinary controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlColors {
    /// Resting control face color.
    pub background: Color,

    /// Hovered control face color.
    pub background_hover: Color,

    /// Pressed control face color.
    pub background_pressed: Color,

    /// Resting control perimeter color.
    pub border: Color,

    /// Hovered or pressed perimeter color.
    pub border_hover: Color,

    /// Control content color.
    pub text: Color,
}

/// Raw list, tree and property-row presentation colors.
///
/// Band and data-row roles remain distinct. The stock selected-row palette includes
/// blue accents, while focus overlays modulate the existing row or band surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListColors {
    /// Header, footer and PropertyEditor section-band background.
    pub header_background: Color,

    /// Background for nested PropertyEditor subsection bands.
    pub subheader_background: Color,

    /// Translucent overlay for a hovered section or subsection band.
    pub band_hover_overlay: Color,

    /// Translucent band overlay when the PropertyEditor owns focus on that band.
    pub band_focused_overlay: Color,

    /// Translucent row overlay supplementing a focused data cell's perimeter.
    pub row_focused_overlay: Color,

    /// Default data-row background.
    pub row_background: Color,

    /// Alternate background used for zebra striping.
    pub row_background_alt: Color,

    /// Hovered data-row background.
    pub row_hover: Color,

    /// Selected data-row background.
    pub row_selected: Color,

    /// Selected data-row background when its view lacks focus.
    pub row_selected_inactive: Color,

    /// Default row text color.
    pub text: Color,

    /// Text color on selected rows.
    pub text_selected: Color,

    /// Edge indicator color for active selection.
    pub selection_indicator: Color,

    /// Transparent tint for pinned-column backgrounds.
    pub pinned_tint: Color,
}

/// Raw input tints for the ComboBox owner's projected state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComboBoxInputColors {
    /// Tint while suggestions are active or a listed item is selected.
    pub browsing: Color,

    /// Tint for a non-empty query with no suggested items when custom input is allowed.
    ///
    /// Application acceptance and commitment remain with their existing owners.
    pub custom: Color,

    /// Tint when the query has no accepted match and custom values are unavailable.
    pub no_match: Color,

    /// Tint while an asynchronous search is pending.
    pub loading: Color,
}

/// Raw default colors for Gauge track, fill and scale presentation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GaugeColors {
    /// Color of the unfilled track or arc.
    pub track: Color,

    /// Default fill color when the consumer supplies no override.
    pub fill: Color,

    /// Needle or pointer color.
    pub needle: Color,

    /// Tick-mark color.
    pub tick: Color,

    /// Tick-label text color.
    pub tick_label: Color,
}

/// Raw colors for Plot-owned chrome and built-in series defaults.
///
/// The consuming Plot retains its scheme, series-style and per-point color
/// precedence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotColors {
    /// Plot content background.
    pub background: Color,

    /// Grid-line color.
    pub grid: Color,

    /// Local crosshair color.
    pub crosshair: Color,

    /// Synchronized crosshair color.
    pub synced_crosshair: Color,

    /// Axis and plot-label text color.
    pub label_text: Color,

    /// Background behind plot labels.
    pub label_background: Color,

    /// Information-panel title color.
    pub info_title: Color,

    /// Information-panel data color.
    pub info_data: Color,

    /// Information-panel label color.
    pub info_label: Color,

    /// Crosshair readout text color.
    pub crosshair_label_text: Color,

    /// Crosshair readout background.
    pub crosshair_label_background: Color,

    /// Fill for the selected plot region.
    pub selection_fill: Color,

    /// Perimeter for the selected plot region.
    pub selection_border: Color,

    /// Perimeter for a box-selection preview.
    pub box_selection_border: Color,

    /// Default drawing-tool color.
    pub tool: Color,

    /// Color of a temporary ghost line.
    pub ghost_line: Color,

    /// Overlay color for drawing tools.
    pub tool_overlay: Color,

    /// Drawing-tool guide color.
    pub tool_guide: Color,

    /// Drawing-tool horizontal reference-line color.
    pub tool_horizontal_line: Color,

    /// Fill for a drawing-tool preview.
    pub tool_preview_fill: Color,

    /// Perimeter for a drawing-tool preview.
    pub tool_preview_border: Color,

    /// Rising-candle color.
    pub candle_up: Color,

    /// Falling-candle color.
    pub candle_down: Color,

    /// Default bar-series color.
    pub bar: Color,

    /// Default line-series color.
    pub line: Color,

    /// Marker fill color.
    pub marker_fill: Color,

    /// Marker perimeter color.
    pub marker_border: Color,

    /// Area-series fill color.
    pub area_fill: Color,

    /// Area-series line color.
    pub area_line: Color,

    /// Positive histogram color.
    pub histogram_positive: Color,

    /// Negative histogram color.
    pub histogram_negative: Color,

    /// Bid-side depth color.
    pub depth_bid: Color,

    /// Ask-side depth color.
    pub depth_ask: Color,

    /// Bearish volume color.
    pub volume_bearish: Color,

    /// Neutral-bearish volume color.
    pub volume_neutral_bearish: Color,

    /// Neutral-bullish volume color.
    pub volume_neutral_bullish: Color,

    /// Bullish volume color.
    pub volume_bullish: Color,

    /// Overlay color for the volume scrim.
    pub volume_scrim: Color,

    /// Neutral annotation color.
    pub annotation_neutral: Color,

    /// Annotation-line color.
    pub annotation_line: Color,

    /// Annotation fill color.
    pub annotation_fill: Color,

    /// Annotation text color.
    pub annotation_text: Color,

    /// Color of increasing values in the information panel.
    pub info_up: Color,

    /// Color of decreasing values in the information panel.
    pub info_down: Color,
}

/// Owned palette values grouped by surface, content and semantic role.
///
/// [`Self::light`] and [`Self::dark`] return the current stock palettes. Consumers
/// select and combine these raw colors under their existing appearance contracts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorSpec {
    /// Chrome, canvas, content and layered-surface colors.
    pub surfaces: SurfaceColors,

    /// Text colors by role.
    pub typography: TextColors,

    /// Icon colors by role.
    pub icons: IconColors,

    /// Perimeter and sculpted-edge colors.
    pub borders: BorderColors,

    /// Action and selection accent colors.
    pub accents: AccentColors,

    /// Control face, perimeter and text colors.
    pub controls: ControlColors,

    /// List, tree and property-row colors.
    pub list: ListColors,

    /// Success, warning, error and information colors.
    pub semantic: SemanticColors,

    /// Scrollbar track and thumb colors.
    pub scrollbars: ScrollbarColors,

    /// ComboBox input-state tints.
    pub combo_box_input: ComboBoxInputColors,

    /// Gauge default colors.
    pub gauge: GaugeColors,

    /// Plot chrome and series-default colors.
    pub plot: PlotColors,
}

impl ColorSpec {
    /// Construct the complete current stock Dark palette.
    ///
    /// Values are returned as owned color records. Applying them to a live theme
    /// uses the application's existing publication and invalidation path.
    pub fn dark() -> Self {
        // SPEC-HAL-012 INV-012-DESKTOP-INK keeps instrument series independent of desktop roles.
        let surfaces = graphite::surfaces();
        let typography = graphite::typography();
        let icons = graphite::icons();
        let borders = graphite::borders();
        let accents = graphite::accents();

        let semantic = SemanticColors {
            success: Color::from_hex(graphite::HEALTHY),
            warning: Color::from_hex(graphite::WARNING),
            error:   Color::from_hex(graphite::CRITICAL),
            info:    Color::from_hex(graphite::ADVISORY),
        };

        let scrollbars = graphite::scrollbars();
        let controls = graphite::controls();
        let list = graphite::list();

        let combo_box_input = ComboBoxInputColors {
            browsing: Color::from_hex(graphite::ACTIVE_FIELD),
            custom:   Color::from_hex(0x222f26),
            no_match: Color::from_hex(0x2a1c1c),
            loading:  Color::from_hex(0x22303a),
        };

        let gauge = GaugeColors {
            track:      Color::from_hex(0x28282E),
            fill:       Color::from_hex(0x4080B8),
            needle:     Color::from_hex(0xE8E8EC),
            tick:       Color::from_hex(0x58585E),
            tick_label: Color::from_hex(0x8A8A90),
        };

        let plot = PlotColors {
            background:                 Color::BLACK,
            grid:                       Color::from_srgb(0.25, 0.25, 0.25, 0.08),
            crosshair:                  Color::from_srgb(0.8, 0.8, 0.8, 0.7),
            synced_crosshair:           Color::from_srgb(0.5, 0.5, 0.5, 0.5),
            label_text:                 Color::from_srgb(0.8, 0.8, 0.8, 0.9),
            label_background:           Color::from_srgb(0.1, 0.1, 0.1, 0.7),
            info_title:                 Color::from_srgb(0.9, 0.9, 0.9, 0.9),
            info_data:                  Color::from_srgb(0.85, 0.85, 0.85, 0.85),
            info_label:                 Color::from_srgb(0.5, 0.5, 0.5, 0.5),
            crosshair_label_text:       Color::from_srgb(1.0, 1.0, 1.0, 0.95),
            crosshair_label_background: Color::from_srgb(0.15, 0.15, 0.2, 0.9),
            selection_fill:             Color::from_srgb(0.4, 0.8, 1.0, 0.12),
            selection_border:           Color::from_srgb(0.4, 0.85, 1.0, 0.5),
            box_selection_border:       Color::from_srgb(0.2, 0.5, 1.0, 0.5),
            tool:                       Color::from_srgb(1.0, 1.0, 1.0, 0.9),
            ghost_line:                 Color::from_srgb(0.5, 0.5, 0.5, 0.3),
            tool_overlay:               Color::from_linear(1.0, 1.0, 1.0, 0.8),
            tool_guide:                 Color::from_linear(0.5, 0.5, 0.5, 0.4),
            tool_horizontal_line:       Color::from_linear(0.8, 0.8, 0.8, 0.6),
            tool_preview_fill:          Color::from_linear(0.3, 0.5, 1.0, 0.1),
            tool_preview_border:        Color::from_linear(0.3, 0.5, 1.0, 0.6),
            candle_up:                  Color::from_linear(0.0, 1.0, 0.0, 1.0),
            candle_down:                Color::from_linear(1.0, 0.0, 0.0, 1.0),
            bar:                        Color::from_srgb(0.3, 0.5, 1.0, 0.7),
            line:                       Color::WHITE,
            marker_fill:                Color::WHITE,
            marker_border:              Color::TRANSPARENT,
            area_fill:                  Color::from_srgb(0.3, 0.5, 1.0, 0.15),
            area_line:                  Color::from_srgb(0.3, 0.5, 1.0, 0.4),
            histogram_positive:         Color::from_hex(0x2ECC71).with_alpha(0.7),
            histogram_negative:         Color::from_hex(0xF05454).with_alpha(0.7),
            depth_bid:                  Color::from_hex(0x2ECC71).with_alpha(0.5),
            depth_ask:                  Color::from_hex(0xF05454).with_alpha(0.5),
            volume_bearish:             Color::from_linear(0.7, 0.1, 0.0, 0.6),
            volume_neutral_bearish:     Color::from_linear(0.4, 0.3, 0.03, 0.6),
            volume_neutral_bullish:     Color::from_linear(0.4, 0.3, 0.12, 0.6),
            volume_bullish:             Color::from_linear(0.0, 0.8, 0.0, 0.6),
            volume_scrim:               Color::from_linear(0.0, 0.0, 0.0, 0.65),
            annotation_neutral:         Color::from_srgb(0.5, 0.5, 0.5, 0.8),
            annotation_line:            Color::from_srgb(1.0, 1.0, 1.0, 0.8),
            annotation_fill:            Color::from_srgb(0.5, 0.5, 0.5, 0.1),
            annotation_text:            Color::WHITE,
            info_up:                    Color::from_srgb(0.18, 0.80, 0.44, 0.95),
            info_down:                  Color::from_srgb(0.94, 0.33, 0.33, 0.95),
        };

        Self {
            surfaces,
            typography,
            icons,
            borders,
            accents,
            controls,
            list,
            semantic,
            scrollbars,
            combo_box_input,
            gauge,
            plot,
        }
    }

    /// Construct the complete current stock Light palette.
    ///
    /// The result includes the stored list, Gauge and Plot defaults alongside the
    /// ordinary surface and semantic roles.
    pub fn light() -> Self {
        // Achromatic desktop surfaces keep hierarchy in luminance,
        // with a separate restrained accent and unchanged semantic roles.
        let surfaces = SurfaceColors {
            chrome:  Color::from_hex(0xE7E7E7), // Title bar, toolstrip, status chrome
            base0:   Color::from_hex(0xECEBE8), // Main canvas
            content: Color::from_hex(0xFDFDFD), // Text fields, table cells, data surfaces.
            level1:  Color::from_hex(0xF2F2F2), // Sidebars, panels
            level2:  Color::from_hex(0xE9E9E9), // Hover states, selected rows
            level3:  Color::from_hex(0xFAFAFA), // Dropdowns, popovers, tooltips
            card:    Color::from_hex(0xFFFFFF), // Elevated card surface
        };

        let typography = TextColors {
            primary:   Color::from_hex(0x1A1A1A), // Body text, data, labels
            secondary: Color::from_hex(0x555555), // Hints, metadata, descriptions
            muted:     Color::from_hex(0x999999), // Disabled text, placeholders
            inverse:   Color::from_hex(0xFFFFFF), // Text on accent backgrounds
        };

        let icons = IconColors {
            primary:   Color::from_hex(0x1A1A1A),
            secondary: Color::from_hex(0x555555),
            muted:     Color::from_hex(0x999999),
            accent:    Color::from_hex(0x647781),
            folder:    Color::from_srgb(0.95, 0.68, 0.25, 1.0), // Bright warm orange
            file:      Color::from_srgb(0.88, 0.87, 0.84, 1.0), // Warm off-white/cream paper
        };

        let borders = BorderColors {
            subtle:    Color::from_hex(0xD5D5D5),
            default:   Color::from_hex(0xB9B9B9),
            strong:    Color::from_hex(0x969696),
            focus:     Color::from_hex(0x647781),
            highlight: Color::from_hex(0xFFFFFF), // SPEC-093 v3: bright side of sculpted edge
            shadow:    Color::from_hex(0xC6C6C6), // Subtle chassis shadow edge
        };

        let accents = AccentColors {
            primary:    Color::from_hex(0x647781),
            hover:      Color::from_hex(0x536670),
            muted:      Color::from_hex(0x647781),
            background: Color::from_hex(0xE5EAEC),
        };

        let semantic = SemanticColors {
            success: Color::from_hex(0x228B22),
            warning: Color::from_hex(0xD97706),
            error:   Color::from_hex(0xC00000),
            info:    Color::from_hex(0x0066CC),
        };

        let scrollbars = ScrollbarColors {
            track:       Color::from_hex(0xF0F0F0),
            // SPEC-HAL-093 v3: scrollbar thumb is subtle, not dominant.
            // Lighter resting color, previous shade promoted to hover.
            thumb:       Color::from_hex(0xB9B9B9),
            thumb_hover: Color::from_hex(0x999999),
        };

        // Control surfaces: clearly visible against base0/level1, neutral (no accent)
        let controls = ControlColors {
            background:         Color::from_hex(0xEAEAEA), // Raised control surface
            background_hover:   Color::from_hex(0xF1F1F1), // Hover state
            background_pressed: Color::from_hex(0xDCDCDC), // Pressed: visible sink
            border:             Color::from_hex(0xB0B0B0), // Control edge
            border_hover:       Color::from_hex(0x909090), // Hover edge emphasis
            text:               Color::from_hex(0x1A1A1A), // High-contrast dark
        };

        // Darker section bands distinguish the hierarchy above the data rows.
        let list = ListColors {
            header_background:     Color::from_hex(0xDFDFDF),                  // PE Section band.
            subheader_background:  Color::from_hex(0xEAEAEA),                  // PE SubSection band.
            band_hover_overlay:    Color::from_hex(0x000000).with_alpha(0.06), // Darken on hover (light theme — overlay over light band base)
            band_focused_overlay:  Color::from_hex(0x000000).with_alpha(0.12), // More pronounced darken when band holds focus
            row_focused_overlay:   Color::from_hex(0x000000).with_alpha(0.08), // Data-row focus overlay — gentler than band; supplements per-cell focus border
            row_background:        Color::from_hex(0xFFFFFF),                  // Data row.
            row_background_alt:    Color::from_hex(0xF3F3F3),                  // Zebra stripe
            row_hover:             Color::from_hex(0xE2EAF4),                  // Hover row
            row_selected:          Color::from_hex(0xCCE4F7),                  // Light blue selection
            row_selected_inactive: Color::from_hex(0xDFEAF2),                  // Subdued blue when unfocused
            text:                  Color::from_hex(0x1A1A1A),                  // Same as typography.primary
            text_selected:         Color::from_hex(0x1A1A1A),                  // Dark text on light blue selection
            selection_indicator:   Color::from_hex(0x0066CC),                  // Blue indicator stripe
            pinned_tint:           Color::from_hex(0x8090A8).with_alpha(0.26), // Cool steel-gray tint for pinned columns
        };

        let combo_box_input = ComboBoxInputColors {
            browsing: Color::from_hex(0xE2EAF4),
            custom:   Color::from_hex(0xE8F3E8),
            no_match: Color::from_hex(0xF7E6D2),
            loading:  Color::from_hex(0xEAEAEA),
        };

        let gauge = GaugeColors {
            track:      Color::from_hex(0xCCCCCC),
            fill:       Color::from_hex(0x0066CC),
            needle:     Color::from_hex(0x1A1A1A),
            tick:       Color::from_hex(0xB5B5B5),
            tick_label: Color::from_hex(0x555555),
        };

        let plot = PlotColors {
            background:                 Color::from_hex(0xFAFBFC),
            grid:                       Color::from_hex(0xAEB7C2).with_alpha(0.32),
            crosshair:                  Color::from_hex(0x3F4852).with_alpha(0.78),
            synced_crosshair:           Color::from_hex(0x66717D).with_alpha(0.58),
            label_text:                 Color::from_hex(0x2B333B).with_alpha(0.96),
            label_background:           Color::from_hex(0xEEF1F4).with_alpha(0.97),
            info_title:                 Color::from_hex(0x252C33).with_alpha(0.96),
            info_data:                  Color::from_hex(0x303840).with_alpha(0.92),
            info_label:                 Color::from_hex(0x56616C).with_alpha(0.82),
            crosshair_label_text:       typography.inverse.with_alpha(0.98),
            crosshair_label_background: accents.primary.with_alpha(0.94),
            selection_fill:             accents.primary.with_alpha(0.12),
            selection_border:           accents.primary.with_alpha(0.55),
            box_selection_border:       accents.primary.with_alpha(0.65),
            tool:                       accents.primary.with_alpha(0.9),
            ghost_line:                 Color::from_hex(0x56616C).with_alpha(0.38),
            tool_overlay:               accents.primary.with_alpha(0.8),
            tool_guide:                 Color::from_hex(0x56616C).with_alpha(0.48),
            tool_horizontal_line:       Color::from_hex(0x3F4852).with_alpha(0.68),
            tool_preview_fill:          accents.primary.with_alpha(0.1),
            tool_preview_border:        accents.primary.with_alpha(0.6),
            candle_up:                  semantic.success,
            candle_down:                semantic.error,
            bar:                        accents.primary.with_alpha(0.58),
            line:                       accents.primary,
            marker_fill:                accents.primary,
            marker_border:              Color::TRANSPARENT,
            area_fill:                  accents.primary.with_alpha(0.14),
            area_line:                  accents.primary.with_alpha(0.5),
            histogram_positive:         semantic.success.with_alpha(0.72),
            histogram_negative:         semantic.error.with_alpha(0.72),
            depth_bid:                  semantic.success.with_alpha(0.5),
            depth_ask:                  semantic.error.with_alpha(0.5),
            volume_bearish:             semantic.error.with_alpha(0.5),
            volume_neutral_bearish:     typography.secondary.with_alpha(0.32),
            volume_neutral_bullish:     typography.secondary.with_alpha(0.32),
            volume_bullish:             semantic.success.with_alpha(0.5),
            volume_scrim:               Color::TRANSPARENT,
            annotation_neutral:         Color::from_hex(0x4F5B66).with_alpha(0.78),
            annotation_line:            Color::from_hex(0x303840).with_alpha(0.82),
            annotation_fill:            Color::from_hex(0x546271).with_alpha(0.06),
            annotation_text:            Color::from_hex(0x20262D),
            info_up:                    semantic.success.with_alpha(0.95),
            info_down:                  semantic.error.with_alpha(0.95),
        };

        Self {
            surfaces,
            typography,
            icons,
            borders,
            accents,
            controls,
            list,
            semantic,
            scrollbars,
            combo_box_input,
            gauge,
            plot,
        }
    }
}

/// Raw spacing tokens in logical layout units.
///
/// [`Self::for_density`] supplies the four preset tables. [`Default`] selects
/// [`DensityMode::Regular`]. Legacy spacing aliases read the stored values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpacingSpec {
    /// Extra-extra-small spacing token.
    pub xxs: f32,

    /// Extra-small spacing token.
    pub xs: f32,

    /// Small spacing token.
    pub s: f32,

    /// Medium spacing token.
    pub m: f32,

    /// Large spacing token.
    pub l: f32,

    /// Extra-large spacing token.
    pub xl: f32,

    /// Double-extra-large spacing token.
    pub x2l: f32,
}

impl SpacingSpec {
    /// Construct the current spacing table for an explicit density.
    ///
    /// All tokens are raw logical values. Compact, Regular, Comfortable and
    /// Intermediate30 retain separate preset tables.
    pub fn for_density(d: DensityMode) -> Self {
        match d {
            DensityMode::Compact => Self {
                xxs: 2.0,
                xs:  4.0,
                s:   6.0,
                m:   7.0,
                l:   9.0,
                xl:  11.0,
                x2l: 16.0,
            },
            DensityMode::Regular => Self {
                xxs: 2.0,
                xs:  4.0,
                s:   6.0,
                m:   8.0,
                l:   10.0,
                xl:  12.0,
                x2l: 16.0,
            },
            DensityMode::Comfortable => Self {
                xxs: 2.0,
                xs:  5.0,
                s:   8.0,
                m:   10.0,
                l:   13.0,
                xl:  16.0,
                x2l: 16.0,
            },
            DensityMode::Intermediate30 => Self {
                xxs: 2.0,
                xs:  4.5,
                s:   7.0,
                m:   9.0,
                l:   11.5,
                xl:  14.0,
                x2l: 16.0,
            },
        }
    }

    // Legacy aliases read the selected density's stored tokens.

    /// Return the stored [`Self::xs`] value through its legacy spacing alias.
    #[inline]
    pub fn s_xs(&self) -> f32 {
        self.xs
    }

    /// Return the stored [`Self::s`] value through its legacy spacing alias.
    #[inline]
    pub fn s_s(&self) -> f32 {
        self.s
    }

    /// Return the stored [`Self::m`] value through its legacy spacing alias.
    #[inline]
    pub fn s_m(&self) -> f32 {
        self.m
    }

    /// Return the stored [`Self::xl`] value through the legacy S-L alias.
    #[inline]
    pub fn s_l(&self) -> f32 {
        self.xl
    }
}

impl Default for SpacingSpec {
    /// Return the Regular density spacing table.
    fn default() -> Self {
        Self::for_density(DensityMode::Regular)
    }
}

/// Raw logical padding tokens for control and container interiors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaddingSpec {
    /// Extra-small internal padding.
    pub xs: f32,

    /// Small internal padding.
    pub s: f32,

    /// Medium internal padding.
    pub m: f32,

    /// Large internal padding.
    pub l: f32,
}

impl Default for PaddingSpec {
    /// Return stock padding tokens of 4, 6, 8 and 10 logical units.
    fn default() -> Self {
        // SPEC-HAL-090 Section 4: Padding tokens
        Self {
            xs: 4.0,
            s:  6.0,
            m:  8.0,
            l:  10.0,
        }
    }
}

/// Raw logical stroke-width tokens for borders.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorderSpec {
    /// Zero-width border token.
    pub b0: f32,

    /// Ordinary border-width token.
    pub b1: f32,

    /// Emphasized border-width token.
    pub b2: f32,
}

impl BorderSpec {
    /// Return the stored [`Self::b1`] value through its legacy name.
    #[inline]
    pub fn standard(&self) -> f32 {
        self.b1
    }
}

impl Default for BorderSpec {
    /// Return stock border-width tokens of 0, 1 and 2 logical units.
    fn default() -> Self {
        // SPEC-HAL-093 border thickness tokens
        Self { b0: 0.0, b1: 1.0, b2: 2.0 }
    }
}

/// Raw logical corner-radius tokens.
///
/// The stock defaults are 0, 2, 3, 4 and 4 for `r0`, `xs`, `s`, `m` and `l`.
/// Consumers retain their own admitted geometry and instance precedence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadiusSpec {
    /// Unrounded corner token.
    pub r0: f32,

    /// Extra-small corner-radius token.
    pub xs: f32,

    /// Small corner-radius token.
    pub s: f32,

    /// Medium corner-radius token.
    pub m: f32,

    /// Large corner-radius token, whose current default is 4.
    pub l: f32,
}

impl Default for RadiusSpec {
    /// Return stock radius tokens of 0, 2, 3, 4 and 4 logical units.
    fn default() -> Self {
        Self {
            r0: 0.0,
            xs: 2.0, // Tooltips, dropdown menus
            s:  3.0, // Popovers, dialog bodies
            m:  4.0,
            l:  4.0,
        }
    }
}

/// Raw scrollbar sizing and hit-expansion inputs in logical units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollbarGeometrySpec {
    /// Track width for a vertical scrollbar or height for a horizontal one.
    pub thickness: f32,

    /// Configured minimum thumb length.
    pub min_thumb_size: f32,

    /// Thumb corner radius.
    pub corner_radius: f32,

    /// Expansion supplied to the hit-region owner around the visual scrollbar.
    pub hit_expansion: f32,
}

impl Default for ScrollbarGeometrySpec {
    /// Return thickness 10, minimum thumb length 22, corner radius 5 and hit expansion 6.
    fn default() -> Self {
        Self {
            thickness:      10.0, // Matches ScrollbarConfig::default().thickness
            min_thumb_size: 22.0, // Matches ScrollbarConfig::default().min_thumb_size
            corner_radius:  5.0,  // Matches ScrollbarConfig::default().corner_radius
            hit_expansion:  6.0,  // Matches ScrollbarConfig::default().hit_expansion
        }
    }
}

/// Raw density-dependent row height and padding inputs.
///
/// The standalone [`Default`] uses Compact. Theme constructors explicitly select
/// their requested density through [`Self::for_density`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListGeometrySpec {
    /// Configured minimum or fallback row height.
    pub row_height_min: f32,

    /// Nominal fixed row height.
    pub row_height: f32,

    /// Horizontal content inset from a row edge.
    pub padding_x: f32,
}

impl ListGeometrySpec {
    /// Construct row geometry for an explicit density.
    ///
    /// | Preset | Minimum height | Row height | Horizontal padding |
    /// | --- | ---: | ---: | ---: |
    /// | Compact | 20 | 24 | 6 |
    /// | Regular | 24 | 28 | 8 |
    /// | Comfortable | 28 | 32 | 12 |
    /// | Intermediate30 | 26 | 30 | 10 |
    pub fn for_density(d: DensityMode) -> Self {
        match d {
            DensityMode::Compact => Self {
                row_height_min: 20.0,
                row_height:     24.0,
                padding_x:      6.0,
            },
            DensityMode::Regular => Self {
                row_height_min: 24.0,
                row_height:     28.0,
                padding_x:      8.0,
            },
            DensityMode::Comfortable => Self {
                row_height_min: 28.0,
                row_height:     32.0,
                padding_x:      12.0,
            },
            DensityMode::Intermediate30 => Self {
                row_height_min: 26.0,
                row_height:     30.0,
                padding_x:      10.0,
            },
        }
    }
}

impl Default for ListGeometrySpec {
    /// Return the Compact list recipe, with row height 24 and horizontal padding 6.
    fn default() -> Self {
        Self::for_density(DensityMode::Compact)
    }
}

/// Raw timing and movement thresholds consumed by interaction owners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InteractionSpec {
    /// Caret blink interval in milliseconds.
    pub caret_blink_ms: u16,

    /// Click-interval threshold in milliseconds.
    pub click_interval_ms: u16,

    /// Hover-delay threshold in milliseconds.
    pub hover_delay_ms: u16,

    /// Pointer-movement tolerance supplied to press handling.
    pub press_slop_px: f32,
}

impl Default for InteractionSpec {
    /// Return stock intervals of 530 ms for caret blinking, 280 ms for clicks and
    /// 40 ms for hover, with a press slop of 3.
    fn default() -> Self {
        Self {
            caret_blink_ms:    530,
            click_interval_ms: 280,
            hover_delay_ms:    40,
            press_slop_px:     3.0,
        }
    }
}

/// Raw near and far shadow-layer parameters for one elevation level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElevationLevel {
    /// Near-layer blur radius.
    pub near_blur: f32,

    /// Near-layer vertical offset.
    pub near_offset_y: f32,

    /// Near-layer opacity.
    pub near_alpha: f32,

    /// Far-layer blur radius.
    pub far_blur: f32,

    /// Far-layer vertical offset.
    pub far_offset_y: f32,

    /// Far-layer opacity.
    pub far_alpha: f32,
}

/// Raw elevation and control-shadow parameters.
///
/// Consumers decide when and where to emit the corresponding paint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSpec {
    /// Five elevation records indexed from 0 through 4.
    /// The stock default has zero blur, offset and alpha at level 0.
    pub elevation: [ElevationLevel; 5],

    /// Inner-shadow blur radius for text inputs.
    pub input_inner_blur: f32,

    /// Inner-shadow opacity for text inputs.
    pub input_inner_alpha: f32,

    /// Inner-shadow blur radius for text areas.
    pub textarea_inner_blur: f32,

    /// Inner-shadow opacity for text areas.
    pub textarea_inner_alpha: f32,

    /// Popup-shadow blur radius.
    pub popup_blur: f32,

    /// Popup-shadow vertical offset.
    pub popup_offset_y: f32,

    /// Popup-shadow opacity.
    pub popup_alpha: f32,

    /// Tooltip-shadow blur radius.
    pub tooltip_blur: f32,

    /// Tooltip-shadow vertical offset.
    pub tooltip_offset_y: f32,

    /// Tooltip-shadow opacity.
    pub tooltip_alpha: f32,
}

/// Tooltip timing and gap inputs copied by the ordinary tooltip owner.
///
/// These fields configure the existing externally advanced timing path.
/// Construction of this value creates no timer or theme subscription.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TooltipSpec {
    /// Initial show-wait threshold in milliseconds.
    pub show_delay_ms: u32,

    /// Leave-wait threshold in milliseconds.
    ///
    /// Zero dismisses directly. A nonzero wait is already non-visible under the
    /// current tooltip manager's visibility query.
    pub hide_delay_ms: u32,

    /// Window in milliseconds for comparison with the retained dismissal marker.
    ///
    /// A matching marker prefills the show wait. Immediate dismissal can reset the
    /// marker, so quick reshow depends on the manager's actual retained state.
    pub reshow_window_ms: u32,

    /// Logical gap between the tooltip trigger and its surface.
    pub gap: f32,
}

impl Default for TooltipSpec {
    /// Return show, hide and reshow thresholds of 500, 0 and 100 ms, with a gap of 4.
    fn default() -> Self {
        Self {
            show_delay_ms:    500,
            hide_delay_ms:    0,
            reshow_window_ms: 100,
            gap:              4.0,
        }
    }
}

impl Default for ShadowSpec {
    /// Return the five stock elevation presets and the input, popup and tooltip
    /// shadow parameters. Elevation 0 is empty.
    fn default() -> Self {
        Self {
            elevation:            [
                ElevationLevel {
                    near_blur:     0.0,
                    near_offset_y: 0.0,
                    near_alpha:    0.0,
                    far_blur:      0.0,
                    far_offset_y:  0.0,
                    far_alpha:     0.0,
                },
                ElevationLevel {
                    near_blur:     0.5,
                    near_offset_y: 0.5,
                    near_alpha:    0.04,
                    far_blur:      1.5,
                    far_offset_y:  1.0,
                    far_alpha:     0.03,
                },
                ElevationLevel {
                    near_blur:     1.0,
                    near_offset_y: 0.5,
                    near_alpha:    0.06,
                    far_blur:      4.0,
                    far_offset_y:  1.5,
                    far_alpha:     0.04,
                },
                ElevationLevel {
                    near_blur:     1.5,
                    near_offset_y: 1.0,
                    near_alpha:    0.08,
                    far_blur:      8.0,
                    far_offset_y:  3.0,
                    far_alpha:     0.06,
                },
                ElevationLevel {
                    near_blur:     2.0,
                    near_offset_y: 1.5,
                    near_alpha:    0.10,
                    far_blur:      12.0,
                    far_offset_y:  4.0,
                    far_alpha:     0.08,
                },
            ],
            input_inner_blur:     1.5,
            input_inner_alpha:    0.04,
            textarea_inner_blur:  2.0,
            textarea_inner_alpha: 0.05,
            popup_blur:           4.0,
            popup_offset_y:       2.0,
            popup_alpha:          0.12,
            tooltip_blur:         2.0,
            tooltip_offset_y:     1.0,
            tooltip_alpha:        0.08,
        }
    }
}

/// Raw cue color, width and softness inputs for focus presentation.
///
/// The consuming widget and framework focus owner qualify actual eligibility and
/// complete cue geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusRingSpec {
    /// Distance configured between a shape and its ring.
    pub spread: f32,

    /// Softness configured for the ring.
    pub softness: f32,

    /// Ring opacity.
    pub alpha: f32,

    /// Color available to the owning control's capture presentation.
    pub capture_color: Color,

    /// Logical indicator width for the consumer's focused state.
    pub focused_width: f32,

    /// Logical indicator width for the consumer's captured state.
    pub captured_width: f32,
}

impl Default for FocusRingSpec {
    /// Return stock spread 1, softness 0.8, alpha 0.35 and indicator widths of 1.
    /// The stored capture color is `0x4B9AFF`.
    fn default() -> Self {
        Self {
            spread:         1.0,
            softness:       0.8,
            alpha:          0.35,
            capture_color:  Color::from_hex(0x4B9AFF),
            focused_width:  1.0,
            captured_width: 1.0,
        }
    }
}

impl FocusRingSpec {
    fn for_theme(is_dark: bool) -> Self {
        if is_dark {
            Self {
                capture_color: Color::from_hex(graphite::THUMB),
                focused_width: 2.0,
                ..Self::default()
            }
        } else {
            Self {
                capture_color: Color::from_hex(0x1D7DFC),
                ..Self::default()
            }
        }
    }
}

/// Consumer-selected category for the shared chrome value adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlChromeCategory {
    /// Raised action-like surfaces, including Buttons and step controls.
    RaisedClickable,

    /// Recessed editable fields and value regions.
    RecessedEditable,

    /// Binary selection controls and their indicators.
    BinarySelector,

    /// Tracks, ranges, sliders and related value indicators.
    TrackRange,

    /// Section and container surfaces.
    SectionContainer,
}

/// State supplied by a consumer to the chrome value adapter.
///
/// The consuming input owner projects its actual state into this vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlChromeState {
    /// Resting state.
    Idle,

    /// Pointer-hovered state.
    Hovered,

    /// Pressed state.
    Pressed,

    /// Focused-state presentation.
    Focused,

    /// Capture or armed-press presentation selected by the consuming control.
    Captured,

    /// Disabled-state presentation.
    Disabled,

    /// Selected-state presentation.
    Selected,
}

/// Validation presentation supplied independently of the chrome state.
///
/// [`Theme::control_chrome`] maps this choice to a perimeter color. The consumer
/// retains ownership of validation results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlValidationState {
    /// Keep the perimeter color selected by the chrome state.
    Neutral,

    /// Use the semantic error perimeter color.
    Error,

    /// Use the semantic warning perimeter color.
    Warning,

    /// Use the semantic success perimeter color.
    Success,
}

/// Local vocabulary for a chrome consumer's focus-cue treatment.
///
/// The consumer applies its actual eligibility, geometry and rendering contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlFocusStyle {
    /// Omit the adapter's focus decoration.
    None,

    /// Use a perimeter ring following the control's corners.
    HairlineRing,

    /// Express the cue by changing the resting perimeter color.
    BorderShift,

    /// Use a stroke around an indicator or thumb.
    IndicatorStroke,

    /// Use an edge stripe for row-style presentation.
    EdgeStripe,
}

/// Raw chrome adapter values returned by [`Theme::control_chrome`].
///
/// The consuming control retains its actual state, focus eligibility and paint
/// ownership.
#[derive(Debug, Clone, Copy)]
pub struct ControlChromeSpec {
    /// Optional face color.
    pub fill: Option<Color>,

    /// Perimeter color after applying validation.
    pub border_color: Color,

    /// Perimeter stroke width.
    pub border_width: f32,

    /// Corner radius returned by the adapter.
    pub radius: f32,

    /// Control content color.
    pub content_color: Color,

    /// Local vocabulary for the cue's presentation.
    pub focus_style: ControlFocusStyle,

    /// Cue color supplied by the adapter.
    pub focus_color: Color,

    /// Cue stroke width supplied by the adapter.
    pub focus_width: f32,
}

/// Solid TextField/ComboBox appearance under SPEC-HAL-012; no metric inputs.
#[derive(Clone, Copy)]
pub(crate) struct InputChrome {
    pub chrome:     ControlChromeSpec,
    pub inner_edge: Color,
    pub affordance: Color,
    pub browsing:   Color,
    pub selection:  Color,
    pub caret:      Color,
}

pub(crate) struct InputSurfaceRecipe {
    pub face:       GradientDef,
    pub inner_edge: GradientDef,
    pub affordance: GradientDef,
}

pub(crate) struct SegmentedControlRecipe {
    pub face:          GradientDef,
    pub disabled:      Option<Color>,
    pub selected:      GradientDef,
    pub selected_edge: Color,
    pub edge:          Color,
}

pub(crate) struct InsetSurfaceRecipe {
    pub edge:       Color,
    pub face:       GradientDef,
    pub inner_edge: GradientDef,
}

pub(crate) struct GroupBoxRecipe {
    pub fill:   Color,
    pub radius: f32,
    pub bands:  [crate::core::paint::SurfaceGradient; 2],
}

pub(crate) struct TabBarRecipe {
    pub selected_relief:      bool,
    pub rail:                 GradientDef,
    pub boundary:             Color,
    pub inactive:             TabBarFaceRecipe,
    pub disabled:             Option<TabBarFaceRecipe>,
    pub selected:             TabBarFaceRecipe,
    pub hovered:              TabBarFaceRecipe,
    pub selected_bevel:       GradientDef,
    pub selected_upper_light: GradientDef,
    pub adjacent_shade:       [GradientDef; 2],
}

pub(crate) struct TabBarFaceRecipe {
    pub edge: Color,
    pub face: GradientDef,
}

pub(crate) struct DateTimePopupRecipe {
    pub body:        Color,
    pub header:      GradientDef,
    pub footer:      GradientDef,
    pub capture:     Color,
    pub selection:   Option<SegmentedControlRecipe>,
    pub unavailable: Color,
    pub range:       Option<Color>,
    pub hover:       Color,
}

pub(crate) struct ColorPickerPopupRecipe {
    pub surface: InsetSurfaceRecipe,
    pub footer:  GradientDef,
}

pub(crate) struct DataViewBandRecipe {
    pub header:           GradientDef,
    pub footer:           GradientDef,
    pub section:          GradientDef,
    pub subsection:       GradientDef,
    pub header_highlight: Color,
}

#[derive(Clone, Copy)]
pub(crate) struct SliderTrackRecipe {
    pub fill:            Color,
    pub thumb:           Color,
    pub thumb_hover:     Color,
    pub thumb_edge:      Color,
    pub thumb_indicator: Color,
}

// ============================================================================
// Theme: The single authoritative theme struct
// ============================================================================

/// Owned configuration values supplied to retained layout and paint consumers.
///
/// Construction and mutation operate on this value. The application and existing
/// framework phase and invalidation owners publish changes to a live widget tree.
/// The public fields retain their ordinary explicit configuration precedence.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// Selected density preset.
    pub density: DensityMode,

    /// Theme material preference for Buttons that inherit it.
    pub button_material_policy: ButtonMaterialPolicy,

    /// Configured widget geometry inputs.
    pub geometry: GeometrySpec,

    /// Configured typography and editor-paint inputs.
    pub typography: TypographySpec,

    /// Surface and semantic palette values.
    pub colors: ColorSpec,

    /// Interaction timing and movement thresholds.
    pub interaction: InteractionSpec,

    /// Defaults for ordinary style primitives.
    pub styles: StyleSpec,

    /// Density-dependent spacing tokens.
    pub spacing: SpacingSpec,

    /// Internal padding tokens.
    pub padding: PaddingSpec,

    /// Border-width tokens.
    pub borders: BorderSpec,

    /// Corner-radius tokens.
    pub radii: RadiusSpec,

    /// Scrollbar geometry and hit-expansion inputs.
    pub scrollbar_geom: ScrollbarGeometrySpec,

    /// Density-dependent list-row geometry.
    pub list_geom: ListGeometrySpec,

    /// Shadow and elevation parameters.
    pub shadows: ShadowSpec,

    /// Cue color, width and softness inputs.
    pub focus_ring: FocusRingSpec,

    /// Tooltip timing and gap inputs.
    pub tooltip: TooltipSpec,

    // Stock palette identity used by is_dark and toggle.
    is_dark: bool,
}

impl Theme {
    pub(crate) fn toolbar_band_gradient(&self, vertical: bool) -> GradientDef {
        let stock = self.stock_material_colors();
        let (top, bottom) = if self.colors.surfaces.chrome == stock.surfaces.chrome {
            if self.is_dark {
                let band = Color::from_hex(graphite::TOOLBAR);
                (band, band)
            } else {
                (Color::from_hex(0xF4F3F1), Color::from_hex(0xE5E4E1))
            }
        } else {
            (self.colors.surfaces.chrome, self.colors.surfaces.chrome)
        };
        let mut gradient = Self::vertical_control_gradient(top, bottom);
        if vertical {
            gradient.p1 = (1.0, 0.0);
        }
        gradient
    }

    pub(crate) fn stock_material_colors(&self) -> ColorSpec {
        if self.is_dark { ColorSpec::dark() } else { ColorSpec::light() }
    }

    pub(crate) fn desktop_button(&self) -> bool {
        self.is_dark && self.colors.controls == graphite::controls() && self.borders.b1 == BorderSpec::default().b1
    }

    // The stock raised trigger and ordinary Button share the same state colors.
    pub(crate) fn desktop_button_chrome(&self, state: ControlChromeState) -> ControlChromeSpec {
        let (face, edge) = match state {
            ControlChromeState::Hovered => (graphite::HOVER, graphite::HOVER_BEVEL),
            ControlChromeState::Pressed => (graphite::PRESSED, graphite::BUTTON_EDGE),
            ControlChromeState::Disabled => (graphite::DISABLED, graphite::SEAM),
            ControlChromeState::Selected => (graphite::TOGGLED, graphite::TOGGLED_EDGE),
            _ => (graphite::FACE, graphite::BUTTON_EDGE),
        };
        ControlChromeSpec {
            fill:          Some(Color::from_hex(face)),
            border_color:  Color::from_hex(edge),
            border_width:  self.borders.b1,
            radius:        if self.radii.s == RadiusSpec::default().s { 2.0 } else { self.radii.s },
            content_color: if state == ControlChromeState::Disabled {
                self.disabled_control_ink()
            } else {
                self.colors.controls.text
            },
            focus_style:   ControlFocusStyle::HairlineRing,
            focus_color:   self.button_focus_color(),
            focus_width:   self.focus_ring.focused_width,
        }
    }

    pub(crate) fn desktop_square_icon_button(&self) -> bool {
        if !self.is_dark {
            return false;
        }

        let geometry = self.geometry.button;
        if self.density == DensityMode::Intermediate30 {
            let stock = GeometrySpec::for_density(self.density, &TypographySpec::default()).button;
            geometry.height == stock.height && geometry.padding_x == stock.padding_x && geometry.padding_y == stock.padding_y
        } else {
            geometry.padding_x == graphite::BUTTON_PADDING_X && graphite::control_height_matches(self.density, geometry.height, geometry.padding_y)
        }
    }

    fn stock_control_fit(&self, height: f32, padding: f32, font_size: f32) -> Option<StockControlFit> {
        // SPEC-HAL-012 stock Dark control height and font fit. Divergent height,
        // padding and typography inputs keep the owning widget's additive path.
        if !self.is_dark || !graphite::control_height_matches(self.density, height, padding) {
            return None;
        }
        let stock = graphite::desktop_typography(self.density);
        let typography = &self.typography;
        (font_size == stock.font_size && typography.line_height == stock.line_height && typography.baseline_offset == stock.baseline_offset)
            .then_some(StockControlFit(height))
    }

    pub(crate) fn button_control_fit(&self) -> Option<StockControlFit> {
        let geometry = self.geometry.button;
        self.stock_control_fit(geometry.height, geometry.padding_y, self.typography.font_size)
    }

    pub(crate) fn field_control_fit(&self) -> Option<StockControlFit> {
        let geometry = self.geometry.text_field;
        self.stock_control_fit(geometry.height, geometry.padding_y, self.typography.input_font_size)
    }

    pub(crate) fn spin_control_fit(&self) -> Option<StockControlFit> {
        let geometry = self.geometry.spin_box;
        self.field_control_fit()
            .filter(|_| geometry.height == self.geometry.text_field.height && geometry.button_width == graphite::STEPPER_WIDTH)
    }

    pub(crate) fn ui_text(&self, size: f32, font: crate::platform::font_manager::DesktopFont) -> crate::core::text_engine::UiText {
        crate::core::text_engine::UiText::new(size, self.is_dark.then_some(font))
    }

    pub(crate) fn ui_body(&self, size: f32) -> crate::core::text_engine::UiText {
        self.ui_text(size, crate::platform::font_manager::DesktopFont::Regular)
    }

    pub(crate) fn ui_value(&self, size: f32) -> crate::core::text_engine::UiText {
        self.ui_text(size, crate::platform::font_manager::DesktopFont::Medium)
    }

    pub(crate) fn desktop_section_ink(&self) -> Color {
        let ink = self.colors.typography.primary;
        if self.is_dark && ink == Color::from_hex(graphite::PRIMARY) {
            Color::from_hex(graphite::SECTION_INK)
        } else {
            ink
        }
    }

    pub(crate) fn desktop_section_font(&self, size: f32) -> crate::core::text_engine::UiText {
        let font = self.ui_text(size, crate::platform::font_manager::DesktopFont::SemiBold);
        if self.is_dark
            && let Ok(gap) = crate::core::text_shaper::ClusterGap::new(size * 0.06)
        {
            return font.with_gap(gap);
        }
        font
    }

    pub(crate) fn desktop_separator(&self) -> Color {
        if self.is_dark && self.colors.borders.subtle == Color::from_hex(graphite::ROW_LINE) {
            Color::from_hex(graphite::SEPARATOR)
        } else {
            self.colors.borders.subtle
        }
    }

    pub(crate) fn desktop_menu(&self) -> bool {
        self.is_dark && self.colors.surfaces.level3 == Color::from_hex(graphite::PANE_HEADER)
    }

    pub(crate) fn menu_padding(&self) -> (f32, f32) {
        let x = self.list_geom.padding_x;
        let stock_x = graphite::list_geometry(self.density).padding_x;
        let x = if self.measured_desktop() && x == stock_x { 10.0 } else { x };
        (x, if self.is_dark { 3.0 } else { 0.0 })
    }

    pub(crate) fn menu_surface(&self) -> Color {
        if self.desktop_menu() { Color::from_hex(graphite::MENU) } else { self.colors.surfaces.level3 }
    }

    pub(crate) fn menu_edge(&self) -> Color {
        let edge = self.colors.borders.strong;
        if self.desktop_menu() && edge == Color::from_hex(graphite::PANEL_EDGE) {
            Color::from_hex(graphite::MENU_EDGE)
        } else {
            edge
        }
    }

    pub(crate) fn desktop_selection_ink(&self) -> Color {
        Color::from_hex(graphite::THUMB)
    }

    pub(crate) fn desktop_row_selection(&self) -> bool {
        self.is_dark && self.colors.list == graphite::list()
    }

    pub(crate) fn data_view_row_height(&self, default: f32) -> f32 {
        if self.measured_desktop() { self.list_geom.row_height } else { default }
    }

    pub(crate) fn data_view_header_height(&self, default: f32) -> f32 {
        if self.measured_desktop() { self.geometry.button.height } else { default }
    }

    pub(crate) fn data_view_text_padding(&self) -> f32 {
        let padding = self.geometry.text_field.padding_x;
        if self.measured_desktop() && padding == graphite::FIELD_PADDING_X {
            self.list_geom.padding_x
        } else {
            padding
        }
    }

    pub(crate) fn tree_indent_step(&self, default: f32) -> f32 {
        if self.is_dark { 18.0 } else { default }
    }

    pub(crate) fn navigation_row_background(&self) -> Color {
        let background = self.colors.list.row_background;
        if self.is_dark && background == graphite::list().row_background {
            self.colors.surfaces.content
        } else {
            background
        }
    }

    pub(crate) fn data_view_value_x(&self, rect: crate::core::math::RectF, inset: f32, width: f32, numeric: bool) -> f32 {
        let leading = rect.x + inset;
        if self.is_dark && numeric { (rect.right() - inset - width).max(leading) } else { leading }
    }

    pub(crate) fn integrated_editor_face(&self, editing: bool, fill: Color) -> Color {
        if editing && self.desktop_input_colors() { Color::from_hex(graphite::PRESSED_FIELD) } else { fill }
    }

    pub(crate) fn text_area_padding(&self) -> (f32, f32) {
        if self.stock_dark_pane_padding() {
            (7.0, 5.0)
        } else {
            (self.padding.m, self.padding.m)
        }
    }

    pub(crate) fn stock_dark_pane_padding(&self) -> bool {
        self.is_dark && self.padding.m == graphite::padding(self.density).m
    }

    pub(crate) fn measured_desktop(&self) -> bool {
        self.is_dark && graphite::desktop_control_height(self.density).is_some()
    }

    pub(crate) fn stock_dark_body_size(&self) -> bool {
        self.is_dark && self.typography.font_size == graphite::desktop_typography(self.density).font_size
    }

    pub(crate) fn desktop_error_ink(&self) -> Color {
        let error = self.colors.semantic.error;
        if self.is_dark && error == Color::from_hex(graphite::CRITICAL) {
            Color::from_hex(0xf08078)
        } else {
            error
        }
    }

    pub(crate) fn toolbar_padding(&self) -> (f32, f32) {
        let main = if self.measured_desktop() && self.stock_dark_pane_padding() { 8.0 } else { self.padding.m };
        let cross = if self.measured_desktop() && self.padding.s == PaddingSpec::default().s {
            5.0
        } else {
            self.padding.s
        };
        (main, cross)
    }

    pub(crate) fn toolbar_group_spacing(&self) -> f32 {
        if self.measured_desktop() && self.spacing.m == graphite::spacing(self.density).m {
            8.0
        } else {
            self.spacing.m
        }
    }

    pub(crate) fn desktop_toolbar_fill(&self) -> Option<Color> {
        (self.is_dark && self.colors.surfaces.chrome == Color::from_hex(graphite::CHROME)).then(|| Color::from_hex(graphite::TOOLBAR))
    }

    pub(crate) fn tab_padding_x(&self) -> f32 {
        let padding = self.geometry.button.padding_x;
        if self.is_dark && self.density != DensityMode::Intermediate30 && padding == graphite::BUTTON_PADDING_X {
            14.0
        } else {
            padding
        }
    }

    pub(crate) fn tab_height(&self) -> f32 {
        let height = self.geometry.button.height;
        if self.is_dark && graphite::desktop_control_height(self.density) == Some(height) {
            height + 2.0
        } else {
            height
        }
    }

    pub(crate) fn disabled_control_ink(&self) -> Color {
        let ink = self.colors.typography.muted;
        if self.is_dark && ink == Color::from_hex(graphite::MUTED) {
            Color::from_hex(graphite::DISABLED_INK)
        } else {
            ink
        }
    }

    /// A field's description follows secondary ink only for the stock Dark foreground.
    /// Keep a supplied foreground and the disabled state (SPEC-HAL-012 INV-012-FIELD-CAPTION-INK).
    pub(crate) fn field_caption_color(&self, disabled: bool) -> Color {
        let ink = &self.colors.typography;
        if disabled {
            self.disabled_control_ink()
        } else if self.is_dark && ink.primary == Color::from_hex(graphite::PRIMARY) {
            ink.secondary
        } else {
            ink.primary
        }
    }

    fn vertical_control_gradient(top: Color, bottom: Color) -> GradientDef {
        GradientDef {
            kind:  GradientKind::Linear,
            stops: vec![ColorStop { offset: 0.0, color: top }, ColorStop { offset: 1.0, color: bottom }],
            p0:    (0.0, 0.0),
            p1:    (0.0, 1.0),
        }
    }

    /// Paint-only values for the ordinary standalone stock input shell.
    pub(crate) fn input_surface_recipe(&self, style: &InputChrome) -> Option<InputSurfaceRecipe> {
        if !self.has_input_surface_recipe(style) {
            return None;
        }
        let face = style.chrome.fill?;
        let (face_bottom, inner_top, inner_bottom) = if self.is_dark {
            (face, style.inner_edge, style.inner_edge)
        } else {
            let highlight = if style.inner_edge == Color::from_hex(0xe7e8e9) { Color::WHITE } else { style.inner_edge };
            (Color::from_hex(0xe8e9ea), highlight, style.inner_edge)
        };
        Some(InputSurfaceRecipe {
            face: Self::vertical_control_gradient(face, face_bottom),
            inner_edge: Self::vertical_control_gradient(inner_top, inner_bottom),
            affordance: self.input_affordance_gradient(face, style.affordance),
        })
    }

    /// HAL012: only ordinary writable text editors refine the stock input face.
    pub(crate) fn text_editor_surface_recipe(&self, style: &InputChrome, state: ControlChromeState) -> Option<InputSurfaceRecipe> {
        let stock = self.stock_material_colors();
        if self.colors.controls.background != stock.controls.background
            || self.colors.surfaces.content != stock.surfaces.content
            || self.colors.borders.default != stock.borders.default
        {
            return None;
        }
        let mut recipe = self.input_surface_recipe(style)?;
        if !self.is_dark {
            let active = matches!(state, ControlChromeState::Focused | ControlChromeState::Captured);
            recipe.face = Self::vertical_control_gradient(Color::WHITE, if active { Color::WHITE } else { Color::from_hex(0xf2f4f5) });
        }
        Some(recipe)
    }

    pub(crate) fn text_editor_placeholder_color(&self, stock_editor: bool) -> Color {
        let stock_color = self.colors.typography.muted == self.stock_material_colors().typography.muted;
        let mut color = if stock_editor && stock_color && !self.is_dark {
            self.colors.typography.secondary
        } else {
            self.colors.typography.muted
        };
        color.a = if stock_editor && stock_color && !self.is_dark && self.typography.placeholder_opacity == TypographySpec::default().placeholder_opacity {
            0.90
        } else {
            self.typography.placeholder_opacity
        };
        color
    }

    fn input_affordance_gradient(&self, face: Color, affordance: Color) -> GradientDef {
        let top = if self.is_dark { affordance } else { face.lerp(affordance, 0.22) };
        Self::vertical_control_gradient(top, affordance)
    }

    pub(crate) fn integrated_input_affordance(&self, style: &InputChrome) -> Option<GradientDef> {
        let defaults = self.stock_material_colors();
        if !self.has_input_surface_recipe(style)
            || self.colors.controls.background != defaults.controls.background
            || self.colors.surfaces.content != defaults.surfaces.content
            || self.colors.borders.default != defaults.borders.default
        {
            return None;
        }
        Some(self.input_affordance_gradient(style.chrome.fill?, style.affordance))
    }

    pub(crate) fn has_input_surface_recipe(&self, style: &InputChrome) -> bool {
        if self.is_dark {
            self.desktop_input_colors()
                && [graphite::FIELD, graphite::ACTIVE_FIELD, graphite::PRESSED_FIELD, graphite::DISABLED_FIELD, graphite::ERROR_FIELD, graphite::BODY]
                    .into_iter().any(|face| style.chrome.fill == Some(Color::from_hex(face)))
                && [graphite::DROPDOWN, graphite::DISABLED_FIELD].into_iter().any(|face| style.affordance == Color::from_hex(face))
        } else {
            style.chrome.fill == Some(Color::from_hex(0xfafafa)) && style.affordance == Color::from_hex(0xe9eaeb)
        }
    }

    pub(crate) fn desktop_input_colors(&self) -> bool {
        self.is_dark
            && self.colors.controls.background == Color::from_hex(graphite::FACE)
            && self.colors.surfaces.content == Color::from_hex(graphite::WELL)
            && self.colors.borders.default == Color::from_hex(graphite::SEAM)
    }

    pub(crate) fn desktop_spin_stepper_width(&self) -> Option<f32> {
        // SPEC-HAL-212 applies to the three measured Dark presets. Intermediate30
        // and supplied step widths keep the existing split allocation.
        (self.is_dark && self.density != DensityMode::Intermediate30 && self.geometry.spin_box.button_width == graphite::STEPPER_WIDTH)
            .then_some(graphite::STEPPER_WIDTH)
    }

    pub(crate) fn desktop_caret_height(&self, measured: f32) -> f32 {
        if self.is_dark && self.density == DensityMode::Regular && self.typography.input_font_size == 13.0 && self.typography.caret_thickness == 1.0 {
            15.0
        } else {
            measured
        }
    }

    /// Shared depth values; callers retain the casting geometry and local order.
    pub(crate) fn control_contact_shadow(&self) -> Option<((f32, f32), f32, Color)> {
        (!self.is_dark).then(|| ((0.0, 0.75), 1.5, Color::from_srgb(0.0, 0.0, 0.0, 0.13)))
    }

    pub(crate) fn ordinary_control_focus(&self) -> bool {
        let defaults = FocusRingSpec::for_theme(self.is_dark);
        self.colors.borders.focus == self.stock_material_colors().borders.focus
            && self.focus_ring.focused_width == defaults.focused_width
            && self.focus_ring.captured_width == defaults.captured_width
            && self.focus_ring.capture_color == defaults.capture_color
    }

    pub(crate) fn control_focus_color(&self, captured: bool) -> Color {
        Color::from_hex(match (self.is_dark, captured) {
            (true, true) => graphite::THUMB,
            (true, false) => graphite::FOCUS,
            (false, true) => 0x55585b,
            (false, false) => 0x77797b,
        })
    }

    pub(crate) fn tab_focus_color(&self) -> Color {
        if self.is_dark { self.colors.borders.focus } else { Color::from_hex(0x505457) }
    }

    fn stock_selector_colors(&self) -> bool {
        let defaults = self.stock_material_colors();
        self.colors.controls.background == defaults.controls.background
            && self.colors.borders.default == defaults.borders.default
            && self.colors.accents.primary == defaults.accents.primary
            && self.colors.accents.hover == defaults.accents.hover
    }

    pub(crate) fn ordinary_segmented_control(&self) -> bool {
        self.stock_selector_colors() && self.colors.surfaces.content == self.stock_material_colors().surfaces.content
    }

    pub(crate) fn segmented_control_recipe(&self, enabled: bool) -> Option<SegmentedControlRecipe> {
        if !self.ordinary_segmented_control() {
            return None;
        }
        let [face_top, face_bottom, mut selected_top, mut selected_bottom, mut selected_edge] = if self.is_dark {
            [graphite::FACE, graphite::FACE, graphite::SEGMENT_ACTIVE, graphite::SEGMENT_ACTIVE, graphite::THUMB]
        } else {
            [0xfafafa, 0xe8e9ea, 0xa2d1f1, 0x79b5e4, 0x4598d0]
        }
        .map(Color::from_hex);
        if self.is_dark && !enabled {
            selected_top = Color::from_hex(graphite::DISABLED);
            selected_bottom = selected_top;
            selected_edge = self.colors.typography.muted;
        } else if !enabled {
            selected_top = selected_top.lerp(face_top, 0.55);
            selected_bottom = selected_bottom.lerp(face_bottom, 0.55);
            selected_edge = selected_edge.lerp(self.colors.borders.default, 0.55);
        }
        Some(SegmentedControlRecipe {
            face: Self::vertical_control_gradient(face_top, face_bottom),
            disabled: self.is_dark.then(|| Color::from_hex(graphite::DISABLED)),
            selected: Self::vertical_control_gradient(selected_top, selected_bottom),
            selected_edge,
            edge: if self.is_dark {
                Color::from_hex(graphite::SEPARATOR)
            } else {
                self.input_chrome(ControlChromeState::Idle).chrome.border_color
            },
        })
    }

    pub(crate) fn ordinary_checkbox(&self) -> bool {
        let defaults = self.stock_material_colors();
        self.stock_selector_colors()
            && self.colors.surfaces.content == defaults.surfaces.content
            && self.colors.surfaces.level2 == defaults.surfaces.level2
            && self.colors.controls.border_hover == defaults.controls.border_hover
    }

    pub(crate) fn ordinary_radio(&self) -> bool {
        self.ordinary_checkbox() && self.colors.borders.focus == self.stock_material_colors().borders.focus
    }

    pub(crate) fn ordinary_switch(&self) -> bool {
        let defaults = self.stock_material_colors();
        self.ordinary_checkbox()
            && self.colors.borders.strong == defaults.borders.strong
            && self.colors.borders.shadow == defaults.borders.shadow
            && self.colors.borders.highlight == defaults.borders.highlight
    }

    fn inset_surface_recipe(edge: Color, top: Color, bottom: Color) -> InsetSurfaceRecipe {
        InsetSurfaceRecipe {
            edge,
            face: Self::vertical_control_gradient(top, bottom),
            inner_edge: Self::vertical_control_gradient(Color::WHITE, bottom),
        }
    }

    pub(crate) fn ordinary_group_box(&self) -> bool {
        let defaults = self.stock_material_colors();
        self.colors.surfaces.base0 == defaults.surfaces.base0
            && self.colors.surfaces.level1 == defaults.surfaces.level1
            && self.colors.borders.default == defaults.borders.default
            && self.colors.borders.subtle == defaults.borders.subtle
            && self.colors.typography.primary == defaults.typography.primary
    }

    pub(crate) fn recessed_group_box(&self) -> GroupBoxRecipe {
        let band = |top, bottom| {
            crate::core::paint::SurfaceGradient::new(Self::vertical_control_gradient(Color::from_hex(top), Color::from_hex(bottom)))
                .expect("fixed GroupBox band colors are valid")
        };
        if self.is_dark {
            GroupBoxRecipe {
                fill:   self.colors.surfaces.level1,
                radius: 4.0,
                bands:  [band(graphite::BACKING, graphite::SEAM), band(graphite::PANEL_EDGE, graphite::QUIET_LIP)],
            }
        } else {
            GroupBoxRecipe {
                fill:   Color::from_hex(0xe7e6e3),
                radius: 4.0,
                bands:  [band(0xc8c6c3, 0xd0cecb), band(0xd8d6d3, 0xf6f5f2)],
            }
        }
    }

    fn checked_selector_colors(&self) -> [Color; 3] {
        if self.is_dark {
            [graphite::INDICATOR, graphite::CHECKED, graphite::CHECKED]
        } else {
            [0x347fb1, 0x4ca9e7, 0x2787cd]
        }
        .map(Color::from_hex)
    }

    /// SPEC-HAL-012 INV-012-GRAPHITE-MICROCONTRAST. The joined stepper and
    /// choice compartments use the same directed edge pair as a raised face.
    pub(crate) fn raised_edges(&self, hover: f32, press: f32) -> (Color, Color) {
        let bevel = self.colors.borders.highlight.lerp(self.colors.controls.border_hover, hover);
        let edge = if self.colors.borders.subtle == Color::from_hex(graphite::ROW_LINE) {
            Color::from_hex(graphite::RAISED_EDGE)
        } else {
            self.colors.borders.subtle
        };
        (bevel.lerp(edge, press), edge.lerp(bevel, press))
    }

    /// The direction changes on the inner rim only (SPEC-HAL-012 INV-012-GRAPHITE-RELIEF).
    fn raised_control(&self, face: Color, hover: f32, press: f32) -> InsetSurfaceRecipe {
        let (top, bottom) = self.raised_edges(hover, press);
        InsetSurfaceRecipe {
            edge:       self.colors.borders.default,
            face:       Self::vertical_control_gradient(face, face),
            inner_edge: Self::vertical_control_gradient(top, bottom),
        }
    }

    pub(crate) fn checkbox_recipe(&self, check: f32, hover: f32, press: f32, disabled: bool) -> InsetSurfaceRecipe {
        let color = Color::from_hex;
        if self.is_dark {
            let (face, edge) = if disabled {
                (color(graphite::DISABLED_FIELD).lerp(color(graphite::INDICATOR), check), color(graphite::DISABLED_FIELD_EDGE))
            } else {
                let face = self.colors.surfaces.content.lerp(color(graphite::PRESSED_FIELD), press.clamp(0.0, 1.0));
                (face.lerp(color(graphite::CHECKED), check), color(graphite::INDICATOR).lerp(color(graphite::SELECTOR_HOVER), hover))
            };
            return InsetSurfaceRecipe {
                edge,
                inner_edge: Self::vertical_control_gradient(face, face),
                face: Self::vertical_control_gradient(face, face),
            };
        }
        let [neutral, neutral_top, neutral_bottom, neutral_inner_top, neutral_inner_bottom] = [0x96989b, 0xfafafa, 0xe8e9ea, 0xffffff, 0xe7e8e9].map(color);
        let [checked_edge, checked_top, checked_bottom] = self.checked_selector_colors();
        let mut edge = neutral.lerp(checked_edge, check);
        let mut top = neutral_top.lerp(checked_top, check);
        let mut bottom = neutral_bottom.lerp(checked_bottom, check);
        let inner_top = neutral_inner_top;
        let mut inner_bottom = neutral_inner_bottom.lerp(color(0x60a9dc), check);
        if disabled {
            let value = neutral.lerp(self.colors.typography.muted, 0.3);
            edge = neutral;
            top = Color::from_hex(0xfafafa).lerp(value, 0.72 * check);
            bottom = Color::from_hex(0xe8e9ea).lerp(value, check);
            inner_bottom = Color::from_hex(0xe7e8e9).lerp(neutral, check);
        } else {
            edge = edge.lerp(self.colors.controls.border_hover, 0.28 * hover);
            let feedback = |color: Color| {
                let raised = color.lighten(0.10 * hover);
                if press > 0.0 {
                    raised.lerp(Color::BLACK, 0.15 * press * press)
                } else {
                    raised.lerp(Color::WHITE, 0.50 * press.abs())
                }
            };
            top = feedback(top);
            bottom = feedback(bottom);
        }
        InsetSurfaceRecipe {
            edge,
            face: Self::vertical_control_gradient(top, bottom),
            inner_edge: Self::vertical_control_gradient(inner_top, inner_bottom),
        }
    }

    pub(crate) fn checkbox_disabled_mark(&self) -> Color {
        if self.is_dark { self.disabled_control_ink() } else { self.colors.surfaces.content }
    }

    pub(crate) fn desktop_selector_mark(&self) -> Color {
        Color::from_hex(graphite::TRACK)
    }

    pub(crate) fn radio_dot(&self, disabled: bool) -> GradientDef {
        if disabled {
            let muted = self.colors.typography.muted;
            Self::vertical_control_gradient(if self.is_dark { muted } else { muted.lighten(0.1) }, muted)
        } else if self.is_dark {
            let ink = self.desktop_selector_mark();
            Self::vertical_control_gradient(ink, ink)
        } else {
            let [_, top, bottom] = self.checked_selector_colors();
            Self::vertical_control_gradient(top, bottom)
        }
    }

    pub(crate) fn switch_track_recipe(&self, on: bool, hover: f32, disabled: bool) -> (Color, GradientDef) {
        if self.is_dark {
            let face = match (disabled, on) {
                (true, _) => Color::from_hex(graphite::DISABLED),
                (false, true) => Color::from_hex(graphite::CHECKED),
                (false, false) => self.colors.surfaces.content.lerp(self.colors.controls.background_hover, hover),
            };
            let edge = Color::from_hex(graphite::INDICATOR).lerp(Color::from_hex(graphite::SELECTOR_HOVER), hover);
            return (edge, Self::vertical_control_gradient(face, face));
        }
        let [edge, top, bottom] = if on && disabled {
            [0x96989b, 0xa6a9ac, 0xc2c5c7].map(Color::from_hex)
        } else if on {
            self.checked_selector_colors()
        } else {
            [0x96989b, 0xc8cacc, 0xdadcdd].map(Color::from_hex)
        };
        let lift = if disabled { 0.0 } else { 0.08 * hover };
        (edge, Self::vertical_control_gradient(top.lighten(lift), bottom.lighten(lift)))
    }

    pub(crate) fn tag_chip_recipe(&self, style: &InputChrome) -> Option<InsetSurfaceRecipe> {
        if !self.has_input_surface_recipe(style) || self.colors.borders.subtle != self.stock_material_colors().borders.subtle {
            return None;
        }
        let (edge, inner_top, inner_bottom, top, bottom) = if self.is_dark {
            (graphite::BACKING, graphite::BEVEL, graphite::SEAM, graphite::FACE, graphite::FACE)
        } else {
            (0xb5b9bc, 0xffffff, 0xc9d1d6, 0xfbfcfc, 0xdde3e7)
        };
        Some(InsetSurfaceRecipe {
            edge:       Color::from_hex(edge),
            inner_edge: Self::vertical_control_gradient(Color::from_hex(inner_top), Color::from_hex(inner_bottom)),
            face:       Self::vertical_control_gradient(Color::from_hex(top), Color::from_hex(bottom)),
        })
    }

    pub(crate) fn tag_chip_close_colors(&self, hovered: bool) -> Option<(Option<Color>, Color)> {
        let defaults = self.stock_material_colors();
        let text = &self.colors.typography;
        let hover = self.colors.controls.background_hover;
        if text.primary != defaults.typography.primary || text.muted != defaults.typography.muted || hover != defaults.controls.background_hover {
            return None;
        }
        if hovered {
            Some((Some(hover), text.primary))
        } else {
            Some((None, if self.is_dark { text.secondary } else { Color::from_hex(0x59646c) }))
        }
    }

    pub(crate) fn tag_popup_checked_fill(&self, style: &InputChrome) -> Option<Color> {
        let defaults = self.stock_material_colors();
        if !self.ordinary_checkbox() || !self.has_input_surface_recipe(style) || self.colors.list.text != defaults.list.text {
            return None;
        }
        Some(if self.is_dark { self.colors.list.row_selected } else { Color::from_hex(0xeef6fc) })
    }

    pub(crate) fn ordinary_tab_bar(&self) -> bool {
        let defaults = self.stock_material_colors();
        self.colors.controls.background == defaults.controls.background
            && self.colors.controls.background_hover == defaults.controls.background_hover
            && self.colors.controls.background_pressed == defaults.controls.background_pressed
            && self.colors.controls.text == defaults.controls.text
            && self.colors.borders.default == defaults.borders.default
            && self.colors.borders.subtle == defaults.borders.subtle
            && self.colors.borders.focus == defaults.borders.focus
            && self.colors.accents.primary == defaults.accents.primary
    }

    pub(crate) fn tab_bar_recipe(&self) -> Option<TabBarRecipe> {
        if !self.ordinary_tab_bar() {
            return None;
        }
        let vertical = |top, bottom| Self::vertical_control_gradient(Color::from_hex(top), Color::from_hex(bottom));
        let face = |edge, top, bottom| TabBarFaceRecipe {
            edge: Color::from_hex(edge),
            face: vertical(top, bottom),
        };
        let bevel = |left, right| GradientDef {
            p1: (1.0, 0.0),
            ..vertical(left, right)
        };
        let upper_ink = if self.is_dark { self.colors.borders.highlight } else { Color::WHITE };
        let mut upper_light = Self::vertical_control_gradient(upper_ink, Color::TRANSPARENT);
        upper_light.stops.insert(
            1,
            ColorStop {
                offset: 0.5,
                color:  upper_ink,
            },
        );
        let shade_ink = if self.is_dark { Color::BLACK } else { Color::from_hex(0x424c53) };
        let contact_shade = |near, far, alpha| GradientDef {
            kind:  GradientKind::Linear,
            stops: vec![
                ColorStop {
                    offset: 0.0,
                    color:  shade_ink.with_alpha(alpha),
                },
                ColorStop {
                    offset: 1.0,
                    color:  Color::TRANSPARENT,
                },
            ],
            p0:    (near, 0.0),
            p1:    (far, 0.0),
        };
        Some(if self.is_dark {
            TabBarRecipe {
                selected_relief:      false,
                rail:                 vertical(graphite::PANE_HEADER, graphite::PANE_HEADER),
                boundary:             self.colors.borders.subtle,
                inactive:             face(graphite::BACKING, graphite::PANE_HEADER, graphite::PANE_HEADER),
                disabled:             Some(face(graphite::BACKING, graphite::DISABLED, graphite::DISABLED)),
                selected:             face(graphite::SEAM, graphite::BODY, graphite::BODY),
                hovered:              face(graphite::BACKING, graphite::HOVER, graphite::HOVER),
                selected_bevel:       bevel(graphite::BEVEL, graphite::RAISED_EDGE),
                selected_upper_light: vertical(graphite::BEVEL, graphite::BEVEL),
                // Indexed by whether the selected tab is to the neighbor's right.
                adjacent_shade:       [contact_shade(0.0, 1.0, 0.0), contact_shade(1.0, 0.0, 0.0)],
            }
        } else {
            TabBarRecipe {
                selected_relief:      true,
                rail:                 vertical(0xe6e8e9, 0xe8eaeb),
                boundary:             Color::from_hex(0xb5b9bc),
                inactive:             face(0xc6cacd, 0xe3e5e6, 0xe8eaeb),
                disabled:             None,
                selected:             face(0xa2aaaf, 0xfafbfc, 0xebeef0),
                hovered:              face(0xbbc1c5, 0xe8ebed, 0xeff0f1),
                selected_bevel:       bevel(0xffffff, 0xa6afb5),
                selected_upper_light: upper_light,
                adjacent_shade:       [contact_shade(0.0, 1.0, 0.18), contact_shade(1.0, 0.0, 0.10)],
            }
        })
    }

    pub(crate) fn date_time_popup_recipe(&self) -> Option<DateTimePopupRecipe> {
        let defaults = self.stock_material_colors();
        if self.colors.surfaces.content != defaults.surfaces.content
            || self.colors.surfaces.level2 != defaults.surfaces.level2
            || self.colors.controls.background != defaults.controls.background
            || self.colors.controls.background_hover != defaults.controls.background_hover
            || self.colors.controls.background_pressed != defaults.controls.background_pressed
            || self.colors.borders.default != defaults.borders.default
            || self.colors.borders.strong != defaults.borders.strong
            || self.colors.borders.subtle != defaults.borders.subtle
            || self.colors.typography.primary != defaults.typography.primary
            || self.colors.typography.secondary != defaults.typography.secondary
            || self.colors.typography.muted != defaults.typography.muted
            || self.colors.list.row_hover != defaults.list.row_hover
        {
            return None;
        }
        let (body, header_top, header_bottom, footer_top, footer_bottom, unavailable, range_fill) = if self.is_dark {
            (graphite::MENU, graphite::TOOLBAR, graphite::TOOLBAR, graphite::TOOLBAR, graphite::TOOLBAR, graphite::DISABLED, graphite::SELECTED)
        } else {
            (0xfafafa, 0xf4f5f5, 0xe8eaeb, 0xf4f5f5, 0xe7e9ea, 0xe8eaeb, 0xe3f1fb)
        };
        let selection = self.segmented_control_recipe(true);
        let range = selection.as_ref().map(|_| Color::from_hex(range_fill));
        Some(DateTimePopupRecipe {
            body: Color::from_hex(body),
            header: Self::vertical_control_gradient(Color::from_hex(header_top), Color::from_hex(header_bottom)),
            footer: Self::vertical_control_gradient(Color::from_hex(footer_top), Color::from_hex(footer_bottom)),
            capture: self.ordinary_input_chrome(ControlChromeState::Captured).chrome.border_color,
            selection,
            unavailable: Color::from_hex(unavailable),
            range,
            hover: self.colors.list.row_hover,
        })
    }

    pub(crate) fn color_picker_popup_recipe(&self) -> Option<ColorPickerPopupRecipe> {
        let defaults = self.stock_material_colors();
        // The legacy custom OK face and Cancel surface retain their authority.
        if self.colors.accents.primary != defaults.accents.primary || self.colors.surfaces.level1 != defaults.surfaces.level1 {
            return None;
        }
        let popup = self.date_time_popup_recipe()?;
        let style = self.input_chrome(ControlChromeState::Idle);
        let input = self.input_surface_recipe(&style)?;
        Some(ColorPickerPopupRecipe {
            surface: InsetSurfaceRecipe {
                edge:       style.chrome.border_color,
                face:       Self::vertical_control_gradient(popup.body, popup.body),
                inner_edge: input.inner_edge,
            },
            footer:  popup.footer,
        })
    }

    pub(crate) fn color_picker_instrument_edge(&self) -> Color {
        let defaults = self.stock_material_colors();
        if self.colors.borders.default == defaults.borders.default {
            self.input_chrome(ControlChromeState::Idle).chrome.border_color
        } else {
            self.colors.borders.default
        }
    }

    pub(crate) fn color_picker_marker_colors(&self) -> (Color, Color) {
        (Color::WHITE, Color::BLACK)
    }

    pub(crate) fn date_time_popup_operation_recipe(&self, apply: bool, state: ControlChromeState) -> InsetSurfaceRecipe {
        let disabled = state == ControlChromeState::Disabled;
        if self.desktop_button() {
            let chrome = self.desktop_button_chrome(state);
            let face = chrome.fill.expect("desktop popup action face");
            return Self::inset_surface_recipe(chrome.border_color, face, face);
        }
        if self.is_dark {
            let (face, hover, press) = match state {
                ControlChromeState::Hovered => (self.colors.controls.background_hover, 1.0, 0.0),
                ControlChromeState::Pressed => (self.colors.controls.background_pressed, 0.0, 1.0),
                ControlChromeState::Disabled => (Color::from_hex(graphite::DISABLED), 0.0, 0.0),
                _ => (self.colors.controls.background, 0.0, 0.0),
            };
            return self.raised_control(face, hover, press);
        }
        let (edge, top, bottom, inner_top, inner_bottom) = if disabled {
            (0xc7cacc, 0xf1f2f2, 0xe6e7e8, 0xf8f9f9, 0xe0e2e3)
        } else if apply {
            (0x96989b, 0xe7e8e8, 0xcdcdcd, 0xffffff, 0xd5d7d8)
        } else {
            (0xaeb1b3, 0xfafafa, 0xe8e9ea, 0xffffff, 0xd5d7d8)
        };
        let edge = Color::from_hex(edge);
        let top = Color::from_hex(top);
        let bottom = Color::from_hex(bottom);
        let inner_top = Color::from_hex(inner_top);
        let inner_bottom = Color::from_hex(inner_bottom);
        let (top, bottom, inner_top, inner_bottom) = match state {
            ControlChromeState::Hovered => (top.lighten(0.16), bottom.lighten(0.16), inner_top, inner_bottom),
            ControlChromeState::Pressed => (bottom.darken(0.10), top.darken(0.10), inner_bottom, inner_top),
            _ => (top, bottom, inner_top, inner_bottom),
        };
        InsetSurfaceRecipe {
            edge,
            face: Self::vertical_control_gradient(top, bottom),
            inner_edge: Self::vertical_control_gradient(inner_top, inner_bottom),
        }
    }

    pub(crate) fn date_time_popup_thumb_gradient(&self, thumb: Color) -> Option<GradientDef> {
        let defaults = self.stock_material_colors().scrollbars;
        (self.colors.scrollbars.thumb == defaults.thumb && self.colors.scrollbars.thumb_hover == defaults.thumb_hover)
            .then(|| Self::vertical_control_gradient(if self.is_dark { thumb } else { thumb.lighten(0.16) }, thumb))
    }

    fn has_data_view_bands(&self) -> bool {
        let defaults = self.stock_material_colors();
        self.colors.list.header_background == defaults.list.header_background
            && self.colors.list.subheader_background == defaults.list.subheader_background
            && self.colors.list.text == defaults.list.text
            && self.colors.typography.primary == defaults.typography.primary
            && self.colors.typography.secondary == defaults.typography.secondary
    }

    pub(crate) fn data_view_title_style(&self) -> Option<crate::core::text_engine::UiText> {
        let defaults = if self.is_dark { graphite::desktop_typography(self.density) } else { TypographySpec::default() };
        let size = if self.measured_desktop() { 12.0 } else { defaults.font_size };
        ((self.is_dark || self.has_data_view_bands())
            && self.typography.font_size == defaults.font_size
            && self.typography.baseline_offset == defaults.baseline_offset)
            .then(|| self.ui_value(size))
    }

    pub(crate) fn data_view_title_ink(&self) -> Color {
        if self.is_dark && self.colors.typography.primary == self.stock_material_colors().typography.primary {
            self.colors.typography.secondary
        } else {
            self.colors.typography.primary
        }
    }

    pub(crate) fn data_view_band_recipe(&self) -> Option<DataViewBandRecipe> {
        self.has_data_view_bands().then(|| {
            let gradient = |top, bottom| Self::vertical_control_gradient(Color::from_hex(top), Color::from_hex(bottom));
            if self.is_dark {
                DataViewBandRecipe {
                    header:           gradient(graphite::BAND, graphite::BAND),
                    footer:           gradient(graphite::CHROME, graphite::CHROME),
                    section:          gradient(graphite::BAND, graphite::BAND),
                    subsection:       gradient(0x2b2d2f, 0x2b2d2f),
                    header_highlight: self.colors.borders.highlight,
                }
            } else {
                DataViewBandRecipe {
                    header:           gradient(0xf5f6f6, 0xe1e3e5),
                    footer:           gradient(0xf1f2f3, 0xe5e7e8),
                    section:          gradient(0xeceeef, 0xdde0e2),
                    subsection:       gradient(0xf3f4f4, 0xe7e9ea),
                    header_highlight: Color::WHITE,
                }
            }
        })
    }

    pub(crate) fn list_view_alternate_background(&self) -> Color {
        let colors = &self.colors.list;
        let defaults = ColorSpec::light().list;
        if !self.is_dark && colors.row_background_alt == defaults.row_background_alt {
            Color::from_hex(0xf6f7f8)
        } else {
            colors.row_background_alt
        }
    }

    pub(crate) fn data_view_pinned_tint(&self) -> Color {
        let tint = self.colors.list.pinned_tint;
        if !self.is_dark && tint == ColorSpec::light().list.pinned_tint {
            tint.with_alpha(0.12)
        } else {
            tint
        }
    }

    pub(crate) fn data_view_guide_ink(&self) -> Option<Color> {
        let defaults = self.stock_material_colors();
        (self.colors.list.row_background == defaults.list.row_background
            && self.colors.list.text == defaults.list.text
            && (!self.is_dark || self.colors.surfaces.content == defaults.surfaces.content))
            .then(|| Color::from_hex(if self.is_dark { graphite::INDICATOR } else { 0xc6cacd }))
    }

    pub(crate) fn data_view_disclosure_recipe(&self, hover: f32, press: f32) -> Option<InsetSurfaceRecipe> {
        let defaults = self.stock_material_colors();
        (self.colors.controls.background == defaults.controls.background
            && self.colors.controls.background_hover == defaults.controls.background_hover
            && self.colors.controls.background_pressed == defaults.controls.background_pressed
            && self.colors.borders.default == defaults.borders.default
            && self.colors.surfaces.content == defaults.surfaces.content
            && self.colors.list.row_background == defaults.list.row_background
            && self.colors.list.text == defaults.list.text)
            .then(|| {
                if self.is_dark {
                    let controls = &self.colors.controls;
                    let face = controls
                        .background
                        .lerp(controls.background_hover, hover)
                        .lerp(controls.background_pressed, press);
                    self.raised_control(face, hover, press)
                } else {
                    Self::inset_surface_recipe(Color::from_hex(0x96989b), Color::from_hex(0xfafafa), Color::from_hex(0xe8e9ea))
                }
            })
    }

    pub(crate) fn tooltip_surface_recipe(&self) -> Option<InsetSurfaceRecipe> {
        let defaults = self.stock_material_colors();
        (!self.is_dark && self.colors.surfaces.level3 == defaults.surfaces.level3 && self.colors.borders.default == defaults.borders.default).then(|| {
            InsetSurfaceRecipe {
                edge:       Color::from_hex(0xaeb1b3),
                inner_edge: Self::vertical_control_gradient(Color::WHITE, Color::from_hex(0xe0e2e3)),
                face:       Self::vertical_control_gradient(Color::from_hex(0xfafaf9), Color::from_hex(0xf0f1f1)),
            }
        })
    }

    pub(crate) fn desktop_tooltip_surface(&self) -> Option<(Color, Color)> {
        (self.desktop_menu() && self.colors.borders.default == Color::from_hex(graphite::SEAM))
            .then_some((self.colors.surfaces.content, self.colors.borders.strong))
    }

    pub(crate) fn tooltip_shadow(&self, mechanical: bool) -> (f32, f32, f32) {
        let shadows = &self.shadows;
        let defaults = ShadowSpec::default();
        if !self.is_dark
            && mechanical
            && shadows.tooltip_offset_y == defaults.tooltip_offset_y
            && shadows.tooltip_blur == defaults.tooltip_blur
            && shadows.tooltip_alpha == defaults.tooltip_alpha
        {
            (1.5, 3.5, 0.16)
        } else {
            (shadows.tooltip_offset_y, shadows.tooltip_blur, shadows.tooltip_alpha)
        }
    }

    pub(crate) fn ordinary_breadcrumbs(&self) -> bool {
        let defaults = self.stock_material_colors();
        self.colors.controls.background_pressed == defaults.controls.background_pressed
            && self.colors.controls.text == defaults.controls.text
            && self.colors.borders.subtle == defaults.borders.subtle
    }

    pub(crate) fn breadcrumb_current_recipe(&self) -> Option<InsetSurfaceRecipe> {
        self.ordinary_breadcrumbs().then(|| {
            if self.is_dark {
                self.raised_control(self.colors.controls.background_pressed, 0.0, 1.0)
            } else {
                Self::inset_surface_recipe(Color::from_hex(0xc5c8ca), Color::from_hex(0xf6f7f7), Color::from_hex(0xe6e8e9))
            }
        })
    }

    pub(crate) fn inactive_track_color(&self) -> Color {
        if self.is_dark && self.colors.surfaces.content == Color::from_hex(graphite::WELL) {
            Color::from_hex(graphite::TRACK)
        } else {
            self.colors.surfaces.content
        }
    }

    pub(crate) fn track_well_lip(&self) -> Color {
        if self.is_dark && self.colors.borders.highlight == Color::from_hex(graphite::BEVEL) && self.slider_track_recipe().is_some() {
            Color::from_hex(graphite::WELL_LIP)
        } else {
            self.colors.borders.highlight
        }
    }

    pub(crate) fn stock_dark_track_cross_metrics(&self) -> bool {
        if !self.is_dark {
            return false;
        }

        let stock = GeometrySpec::for_density(self.density, &self.typography).slider;
        let track_thickness = if self.density == DensityMode::Intermediate30 {
            stock.track_thickness
        } else {
            graphite::TRACK_THICKNESS
        };
        let geometry = self.geometry.slider;
        geometry.thumb_diameter == stock.thumb_diameter && geometry.track_thickness == track_thickness
    }

    pub(crate) fn slider_track_recipe(&self) -> Option<SliderTrackRecipe> {
        if !self.stock_selector_colors() {
            return None;
        }
        if self.is_dark {
            // SPEC-HAL-012 INV-012-GRAPHITE-THUMB. The track, range and
            // standalone switch share ink, while each owns its hover sample.
            let edge = self.colors.borders.strong;
            let mark = self.colors.icons.secondary;
            return Some(SliderTrackRecipe {
                fill:            self.colors.accents.primary,
                thumb:           Color::from_hex(graphite::THUMB),
                thumb_hover:     Color::from_hex(graphite::THUMB_HOVER),
                thumb_edge:      if edge == Color::from_hex(graphite::PANEL_EDGE) {
                    Color::from_hex(graphite::SEPARATOR)
                } else {
                    edge
                },
                thumb_indicator: if mark == Color::from_hex(graphite::SECONDARY) { Color::from_hex(graphite::BACKING) } else { mark },
            });
        }
        Some(SliderTrackRecipe {
            fill:            Color::from_hex(0x3299de),
            thumb:           Color::from_hex(0xf1f2f2),
            thumb_hover:     Color::from_hex(0xf1f2f2),
            thumb_edge:      self.input_chrome(ControlChromeState::Idle).chrome.border_color,
            thumb_indicator: Color::from_hex(0xa6a9ab),
        })
    }

    /// The caller qualifies keyboard Capture for this exact paint owner/part.
    pub(crate) fn track_accent_colors(&self, keyboard_captured: bool) -> (Color, Color) {
        if keyboard_captured {
            let capture = self.focus_ring.capture_color;
            return (capture, capture.lighten(0.04));
        }
        let defaults = if self.is_dark { ColorSpec::dark() } else { ColorSpec::light() };
        let accents = self.colors.accents;
        // Explicit product accents remain controlling outside keyboard Capture.
        if accents.primary != defaults.accents.primary || accents.hover != defaults.accents.hover {
            return (accents.primary, accents.hover);
        }
        if self.is_dark {
            (self.colors.accents.primary, self.colors.accents.hover)
        } else {
            (Color::from_hex(0x727679), Color::from_hex(0x656A6F))
        }
    }

    pub(crate) fn text_selection_color(&self) -> Color {
        let muted = self.colors.accents.muted;
        let capture = self.focus_ring.capture_color;
        let stock_dark_capture = self.is_dark && capture == FocusRingSpec::for_theme(true).capture_color;
        let selection = if muted != self.stock_material_colors().accents.muted || stock_dark_capture {
            muted
        } else {
            capture
        };
        selection.with_alpha(self.typography.selection_alpha)
    }

    pub(crate) fn input_chrome(&self, state: ControlChromeState) -> InputChrome {
        if self.desktop_input_colors() {
            use ControlChromeState::*;
            let (face, edge) = match state {
                Hovered => (graphite::FIELD, Color::from_hex(graphite::INDICATOR)),
                Pressed => (graphite::PRESSED_FIELD, Color::from_hex(graphite::FIELD_EDGE)),
                Focused => (graphite::ACTIVE_FIELD, self.colors.borders.focus),
                Captured => (graphite::ACTIVE_FIELD, self.focus_ring.capture_color),
                Disabled => (graphite::DISABLED_FIELD, Color::from_hex(graphite::DISABLED_FIELD_EDGE)),
                _ => (graphite::FIELD, Color::from_hex(graphite::FIELD_EDGE)),
            };
            let face = Color::from_hex(face);
            let affordance = Color::from_hex(if state == Disabled { graphite::DISABLED_FIELD } else { graphite::DROPDOWN });
            let mut chrome = self.control_chrome(ControlChromeCategory::RecessedEditable, state, ControlValidationState::Neutral);
            chrome.fill = Some(face);
            chrome.border_color = edge;
            chrome.focus_color = edge;
            chrome.content_color = if state == Disabled { self.disabled_control_ink() } else { self.colors.typography.primary };
            return InputChrome {
                chrome,
                inner_edge: face,
                affordance,
                browsing: face,
                selection: self.text_selection_color(),
                caret: self.colors.typography.primary,
            };
        }
        if self.is_dark() {
            let mut chrome = self.control_chrome(ControlChromeCategory::RecessedEditable, state, ControlValidationState::Neutral);
            let disabled = state == ControlChromeState::Disabled;
            let surface = if disabled && self.colors.surfaces.content == Color::from_hex(graphite::WELL) {
                Color::from_hex(graphite::DISABLED)
            } else {
                self.colors.surfaces.content
            };
            let affordance = if disabled && self.colors.controls.background == Color::from_hex(graphite::FACE) {
                Color::from_hex(graphite::DISABLED)
            } else {
                self.colors.controls.background
            };
            chrome.fill = Some(surface);
            chrome.border_color = match state {
                ControlChromeState::Captured => self.focus_ring.capture_color,
                ControlChromeState::Focused => self.colors.borders.focus,
                ControlChromeState::Disabled => self.colors.borders.subtle,
                _ => self.colors.borders.default,
            };
            chrome.focus_color = chrome.border_color;
            return InputChrome {
                chrome,
                inner_edge: self.colors.borders.subtle,
                affordance,
                browsing: surface.lerp(affordance, 0.5),
                selection: self.text_selection_color(),
                caret: self.colors.typography.primary,
            };
        }
        let (surface, edge, inner, affordance, focus) = (0xfafafa, 0x96989b, 0xe7e8e9, 0xe9eaeb, 0x55585b);
        let surface = Color::from_hex(surface);
        let affordance = Color::from_hex(affordance);
        let mut chrome = self.control_chrome(ControlChromeCategory::RecessedEditable, state, ControlValidationState::Neutral);
        chrome.fill = Some(surface);
        chrome.border_color = match state {
            ControlChromeState::Captured => self.focus_ring.capture_color,
            ControlChromeState::Focused => Color::from_hex(focus),
            ControlChromeState::Disabled => Color::from_hex(inner),
            _ => Color::from_hex(edge),
        };
        chrome.focus_color = chrome.border_color;
        InputChrome {
            chrome,
            inner_edge: Color::from_hex(inner),
            affordance,
            browsing: surface.lerp(affordance, 0.5),
            selection: self.text_selection_color(),
            caret: self.colors.typography.primary,
        }
    }

    pub(crate) fn ordinary_input_chrome(&self, state: ControlChromeState) -> InputChrome {
        let mut style = self.input_chrome(state);
        if !self.is_dark || self.has_input_surface_recipe(&style) {
            let color = match state {
                ControlChromeState::Focused => {
                    let configured = self.colors.borders.focus;
                    if configured == self.stock_material_colors().borders.focus {
                        self.control_focus_color(false)
                    } else {
                        configured
                    }
                }
                ControlChromeState::Captured => {
                    let configured = self.focus_ring.capture_color;
                    if configured == FocusRingSpec::for_theme(self.is_dark).capture_color {
                        self.control_focus_color(true)
                    } else {
                        configured
                    }
                }
                _ => style.chrome.border_color,
            };
            style.chrome.border_color = color;
            style.chrome.focus_color = color;
        }
        style
    }

    pub(crate) fn time_picker_chrome(&self, state: ControlChromeState, standalone: bool) -> InputChrome {
        let mut style = if standalone { self.ordinary_input_chrome(state) } else { self.input_chrome(state) };
        let defaults = if self.is_dark { ColorSpec::dark() } else { ColorSpec::light() };

        // Preserve the public theme inputs used by the existing TimePicker.
        if self.colors.surfaces.content != defaults.surfaces.content {
            style.chrome.fill = Some(self.colors.surfaces.content);
        }
        if self.colors.surfaces.level2 != defaults.surfaces.level2 {
            style.affordance = self.colors.surfaces.level2;
        }
        let border = match state {
            ControlChromeState::Focused | ControlChromeState::Captured => {
                (self.colors.borders.focus != defaults.borders.focus).then_some(self.colors.borders.focus)
            }
            _ => (self.colors.borders.default != defaults.borders.default).then_some(self.colors.borders.default),
        };
        if let Some(border) = border {
            style.chrome.border_color = border;
        }
        if state == ControlChromeState::Captured && self.focus_ring.capture_color != FocusRingSpec::for_theme(self.is_dark).capture_color {
            style.chrome.focus_color = self.focus_ring.capture_color;
        }
        style
    }
    pub(crate) fn tag_input_chrome(&self, state: ControlChromeState, validation_error: bool, standalone: bool) -> InputChrome {
        let mut style = if standalone { self.ordinary_input_chrome(state) } else { self.input_chrome(state) };
        let defaults = if self.is_dark { ColorSpec::dark() } else { ColorSpec::light() };
        if self.colors.surfaces.content != defaults.surfaces.content {
            style.chrome.fill = Some(self.colors.surfaces.content);
        }
        if self.colors.controls.background != defaults.controls.background {
            style.affordance = self.colors.controls.background;
        }
        let focused = matches!(state, ControlChromeState::Focused | ControlChromeState::Captured);
        let border = if focused {
            (self.colors.borders.focus != defaults.borders.focus).then_some(self.colors.borders.focus)
        } else {
            (self.colors.borders.default != defaults.borders.default).then_some(self.colors.borders.default)
        };
        if let Some(border) = border {
            style.chrome.border_color = border;
        }
        if state == ControlChromeState::Captured && self.focus_ring.capture_color != FocusRingSpec::for_theme(self.is_dark).capture_color {
            style.chrome.border_color = self.focus_ring.capture_color;
        }
        style.chrome.focus_color = style.chrome.border_color;
        style.chrome.border_width = self.control_border(focused, false, validation_error).1;
        if validation_error {
            if focused {
                style.inner_edge = style.chrome.border_color;
            }
            if self.desktop_input_colors() && self.colors.semantic.error == Color::from_hex(graphite::CRITICAL) {
                style.chrome.border_color = Color::from_hex(graphite::ERROR_EDGE);
                if state != ControlChromeState::Disabled {
                    style.chrome.fill = Some(Color::from_hex(graphite::ERROR_FIELD));
                }
                if !focused {
                    style.chrome.focus_color = style.chrome.border_color;
                }
            } else {
                style.chrome.border_color = self.colors.semantic.error;
            }
        }
        if self.colors.accents.primary != defaults.accents.primary {
            style.caret = self.colors.accents.primary;
        }
        style
    }

    pub(crate) fn text_area_chrome(&self, state: ControlChromeState, standalone: bool) -> InputChrome {
        let mut style = if standalone { self.ordinary_input_chrome(state) } else { self.input_chrome(state) };
        let defaults = if self.is_dark { ColorSpec::dark() } else { ColorSpec::light() };
        if self.colors.surfaces.content != defaults.surfaces.content {
            style.chrome.fill = Some(self.colors.surfaces.content);
        }
        let border = match state {
            ControlChromeState::Captured => {
                (self.focus_ring.capture_color != FocusRingSpec::for_theme(self.is_dark).capture_color).then_some(self.focus_ring.capture_color)
            }
            ControlChromeState::Focused => (self.colors.borders.focus != defaults.borders.focus).then_some(self.colors.borders.focus),
            ControlChromeState::Disabled => (self.colors.borders.subtle != defaults.borders.subtle).then_some(self.colors.borders.subtle),
            _ => (self.colors.borders.default != defaults.borders.default).then_some(self.colors.borders.default),
        };
        if let Some(border) = border {
            style.chrome.border_color = border;
        }
        style.chrome.focus_color = style.chrome.border_color;
        if self.colors.accents.primary != defaults.accents.primary {
            style.caret = self.colors.accents.primary;
        }
        style
    }

    /// Build owned, unprepared Button paint values from this Theme.
    ///
    /// The stock recipe supplies resting, hovered, pressed and disabled faces,
    /// ordinary Button padding and independent focus values.
    /// The contract's selection owner controls whether selected paint is included.
    ///
    /// Selector qualification, explicit instance padding and material or resource
    /// admission remain with the appearance and consuming Button owners.
    pub fn button_appearance_values(&self, contract: &crate::core::appearance::ButtonAppearanceContract) -> crate::core::appearance::ButtonAppearanceValues {
        use crate::core::{
            appearance::{AppearanceStroke, AppearanceSurface},
            paint::{ColorStop, GradientDef, GradientKind, SurfaceGradient},
        };

        let mut values = self.button_material_appearance_values(contract);

        if self.desktop_button() {
            // SPEC-HAL-012 INV-012-DESKTOP-CONTROLS. Flat stock faces resolve
            // through the existing Button values and retain explicit precedence.
            for (paint, state) in [
                (&mut values.resting, ControlChromeState::Idle),
                (&mut values.hovered, ControlChromeState::Hovered),
                (&mut values.pressed, ControlChromeState::Pressed),
                (&mut values.disabled, ControlChromeState::Disabled),
                (&mut values.selected, ControlChromeState::Selected),
            ] {
                if let Some(paint) = paint {
                    let chrome = self.desktop_button_chrome(state);
                    paint.surface = AppearanceSurface::Solid(chrome.fill.expect("desktop Button face"));
                    paint.underlay = None;
                    paint.radius = chrome.radius;
                    paint.border = Some(AppearanceStroke {
                        color: chrome.border_color,
                        width: chrome.border_width,
                    });
                    paint.content_color = chrome.content_color;
                }
            }
            if let Some(focus) = &mut values.focus {
                focus.color = self.button_focus_color();
            }
            return values;
        }

        if self.is_dark {
            // The authored palette retains its existing shared relief path.
            let controls = &self.colors.controls;
            let states = [
                (controls.background, 0.0, 0.0),
                (controls.background_hover, 1.0, 0.0),
                (controls.background_pressed, 0.0, 1.0),
                (Color::from_hex(graphite::DISABLED), 0.0, 0.0),
            ];
            for (paint, (face, hover, press)) in [&mut values.resting, &mut values.hovered, &mut values.pressed, &mut values.disabled]
                .into_iter()
                .zip(states)
            {
                if let Some(paint) = paint {
                    let recipe = self.raised_control(face, hover, press);
                    // Retain the prepared Button surface path. Equal face stops
                    // leave the directional change entirely on the narrow rim.
                    paint.surface = AppearanceSurface::Gradient(SurfaceGradient::new(recipe.face).expect("flat Button face"));
                    paint.underlay = Some(AppearanceSurface::Gradient(SurfaceGradient::new(recipe.inner_edge).expect("bounded Button rim")));
                    paint.radius = self.radii.s.min(3.0);
                    paint.border = Some(AppearanceStroke {
                        color: if controls.border == Color::from_hex(graphite::BUTTON_EDGE) {
                            Color::from_hex(graphite::RAISED_EDGE)
                        } else {
                            controls.border
                        },
                        width: self.borders.b1,
                    });
                    paint.content_color = controls.text;
                }
            }
            if let Some(paint) = &mut values.disabled {
                paint.content_color = self.colors.typography.muted;
            }
            if let Some(focus) = &mut values.focus {
                focus.color = self.button_focus_color();
            }
            return values;
        }

        let states = [
            ([0xECECEC, 0xE5E5E5, 0xDDDDDD, 0xD6D6D6], [0xFFFFFF, 0xF4F4F4, 0xCCCCCC, 0xBDBDBD], 0x868686),
            ([0xF4F4F4, 0xEDEDED, 0xE5E5E5, 0xDEDEDE], [0xFFFFFF, 0xFAFAFA, 0xD4D4D4, 0xC3C3C3], 0x7E7E7E),
            ([0xC8C8C8, 0xCFCFCF, 0xD7D7D7, 0xDEDEDE], [0xB0B0B0, 0xC1C1C1, 0xE2E2E2, 0xF3F3F3], 0x858585),
            ([0xE6E6E6, 0xE3E3E3, 0xDFDFDF, 0xDCDCDC], [0xEFEFEF, 0xE9E9E9, 0xD3D3D3, 0xC6C6C6], 0xB7B7B7),
        ];

        let gradient = |colors: [u32; 4]| {
            AppearanceSurface::Gradient(
                SurfaceGradient::new(GradientDef {
                    kind:  GradientKind::Linear,
                    stops: [0.0, 0.18, 0.74, 1.0]
                        .into_iter()
                        .zip(colors)
                        .map(|(offset, color)| ColorStop {
                            offset,
                            color: Color::from_hex(color),
                        })
                        .collect(),
                    p0:    (0.5, 0.0),
                    p1:    (0.5, 1.0),
                })
                .expect("default Button gradient is valid"),
            )
        };

        for (paint, (face, bevel, edge)) in [&mut values.resting, &mut values.hovered, &mut values.pressed, &mut values.disabled]
            .into_iter()
            .zip(states)
        {
            if let Some(paint) = paint {
                paint.underlay = Some(gradient(bevel));
                paint.surface = gradient(face);
                paint.radius = self.radii.s.min(3.0);
                paint.border = Some(AppearanceStroke {
                    color: Color::from_hex(edge),
                    width: self.borders.b1 * 0.65,
                });
            }
        }

        // Project disabled content independently of the face gradients.
        if let Some(paint) = &mut values.disabled {
            paint.content_color = Color::from_hex(0x949496);
        }

        // Use the shared ordinary Button color for the independent focus cue.
        if let Some(focus) = &mut values.focus {
            focus.color = self.button_focus_color();
        }

        values
    }

    fn button_focus_color(&self) -> Color {
        if self.is_dark { self.colors.borders.focus } else { Color::from_hex(0x6C6E70) }
    }

    // Resolve the explicit action request with the shared metrics, disabled
    // precedence and independent focus cue (HAL-012 INV-012-ACTION-STATE).
    pub(crate) fn button_tone_appearance_values(
        &self,
        contract: &crate::core::appearance::ButtonAppearanceContract,
        tone: crate::core::appearance::ButtonTone,
    ) -> crate::core::appearance::ButtonAppearanceValues {
        use crate::core::appearance::{AppearanceStroke, AppearanceSurface, ButtonTone, contrasted_color};

        let mut values = self.button_appearance_values(contract);
        let colors = &self.colors;
        let stock_role = match tone {
            ButtonTone::Primary => colors.accents.primary == graphite::accents().primary,
            ButtonTone::Destructive | ButtonTone::Danger => colors.semantic.error == Color::from_hex(graphite::CRITICAL),
        };
        let (faces, edges, ink) = if self.is_dark && stock_role {
            let (faces, edges, ink) = match tone {
                ButtonTone::Primary => ([0xb9bec2, 0xd3d7da, 0x9a9fa3], [0xcfd3d6; 3], 0x121314),
                ButtonTone::Destructive => ([0x4a2624, 0x5e2c29, graphite::ERROR_FIELD], [0xb8483f, 0xd65a50, 0xb8483f], 0xf4a59f),
                ButtonTone::Danger => ([graphite::CRITICAL, 0xd04339, 0xa72a24], [graphite::ERROR_EDGE, 0xd65a50, graphite::ERROR_EDGE], 0xffffff),
            };
            (faces.map(Color::from_hex), edges.map(Color::from_hex), Color::from_hex(ink))
        } else {
            let (faces, edges, ink) = match tone {
                ButtonTone::Primary => (
                    [
                        colors.accents.primary,
                        colors.accents.hover,
                        colors.accents.primary.lerp(colors.typography.primary, 0.18),
                    ],
                    [colors.accents.primary; 3],
                    colors.typography.inverse,
                ),
                ButtonTone::Destructive => (
                    [
                        colors.controls.background.lerp(colors.semantic.error, 0.10),
                        colors.controls.background_hover.lerp(colors.semantic.error, 0.18),
                        colors.controls.background_pressed.lerp(colors.semantic.error, 0.24),
                    ],
                    [colors.semantic.error; 3],
                    colors.semantic.error,
                ),
                ButtonTone::Danger => (
                    [
                        colors.semantic.error,
                        colors.semantic.error.lerp(Color::WHITE, 0.06),
                        colors.semantic.error.lerp(Color::BLACK, 0.18),
                    ],
                    [colors.semantic.error; 3],
                    colors.typography.inverse,
                ),
            };
            (faces, edges, ink)
        };
        for ((paint, face), edge) in [&mut values.resting, &mut values.hovered, &mut values.pressed]
            .into_iter()
            .zip(faces)
            .zip(edges)
        {
            if let Some(paint) = paint {
                paint.surface = AppearanceSurface::Solid(face);
                paint.underlay = None;
                paint.border = Some(AppearanceStroke {
                    color: edge,
                    width: self.borders.b1,
                });
                paint.content_color = if self.is_dark && stock_role { ink } else { contrasted_color(ink, face, self.is_dark) };
            }
        }
        values
    }

    // Explicit material requests retain their existing companion chrome.
    pub(crate) fn button_inline_appearance_values(
        &self,
        contract: &crate::core::appearance::ButtonAppearanceContract,
    ) -> crate::core::appearance::ButtonAppearanceValues {
        use crate::core::{
            appearance::{AppearanceStroke, AppearanceSurface, ButtonAppearanceMetrics, ButtonAppearanceValues, ButtonPaintValues},
            layout::Padding,
        };
        let paint = |surface, content_color, border| ButtonPaintValues {
            surface: AppearanceSurface::Solid(surface),
            radius: self.radii.s,
            content_color,
            underlay: None,
            border,
            overlay: None,
        };
        let edge = Some(AppearanceStroke {
            color: self.colors.borders.default,
            width: self.borders.b1,
        });
        let active = |surface| paint(surface, self.colors.typography.primary, edge.clone());
        ButtonAppearanceValues {
            metrics:  Some(ButtonAppearanceMetrics {
                padding: Padding::symmetric(self.spacing.xxs, 0.0),
            }),
            resting:  Some(paint(Color::TRANSPARENT, self.colors.typography.primary, None)),
            hovered:  Some(active(self.colors.controls.background_hover)),
            pressed:  Some(active(self.colors.controls.background_pressed)),
            disabled: Some(paint(Color::TRANSPARENT, self.colors.typography.muted, None)),
            selected: contract.selection_owner().map(|_| active(self.colors.controls.background_pressed)),
            focus:    Some(AppearanceStroke {
                color: self.colors.borders.focus,
                width: self.focus_ring.focused_width,
            }),
        }
    }

    // Explicit toolbar chrome keeps ordinary Button metrics and focus. Product
    // selection prepares hover/press values without changing resolver precedence.
    pub(crate) fn button_toolbar_appearance_values(
        &self,
        contract: &crate::core::appearance::ButtonAppearanceContract,
        tone: crate::core::appearance::ToolbarButtonTone,
        selected: bool,
    ) -> crate::core::appearance::ButtonAppearanceValues {
        use crate::core::{
            appearance::{AppearanceStroke, AppearanceSurface, ButtonAppearanceMetrics, ButtonAppearanceValues, ButtonPaintValues, ToolbarButtonTone},
            layout::Padding,
        };

        let colors = &self.colors;
        let destructive = tone == ToolbarButtonTone::Destructive;
        let desktop = self.desktop_button();
        let selected_face = if desktop { Color::from_hex(graphite::TOGGLED) } else { colors.accents.background };
        let selected_edge = if desktop { Color::from_hex(graphite::TOGGLED_EDGE) } else { colors.accents.primary };
        let rest_ink = if destructive && desktop {
            Color::from_hex(0xf4a59f)
        } else if destructive {
            colors.semantic.error.lerp(colors.typography.primary, 0.35)
        } else {
            colors.typography.secondary
        };
        let active_ink = if destructive {
            colors.semantic.error.lerp(colors.typography.primary, if self.is_dark() { 0.55 } else { 0.15 })
        } else {
            colors.typography.primary
        };
        let edge = |color| Some(AppearanceStroke { color, width: self.borders.b1 });
        let paint = |surface, content_color, border| ButtonPaintValues {
            surface: AppearanceSurface::Solid(surface),
            radius: self.geometry.button.radius,
            content_color,
            underlay: None,
            border,
            overlay: None,
        };
        let danger_edge = colors.semantic.error.lerp(colors.borders.default, 0.35);
        let hover_face = if selected {
            selected_face.lerp(colors.controls.background_hover, 0.20)
        } else if destructive {
            colors.controls.background_hover.lerp(colors.semantic.error, 0.08)
        } else {
            colors.controls.background_hover
        };
        let press_face = if selected {
            selected_face.lerp(colors.controls.background_pressed, 0.30)
        } else if destructive {
            colors.controls.background_pressed.lerp(colors.semantic.error, 0.14)
        } else {
            colors.controls.background_pressed
        };
        let active_edge = |neutral| {
            if selected {
                selected_edge
            } else if destructive {
                danger_edge
            } else {
                neutral
            }
        };

        ButtonAppearanceValues {
            metrics:  Some(ButtonAppearanceMetrics {
                padding: Padding::symmetric(self.geometry.button.padding_x, self.geometry.button.padding_y),
            }),
            resting:  Some(paint(Color::TRANSPARENT, rest_ink, None)),
            hovered:  Some(paint(hover_face, active_ink, edge(active_edge(colors.borders.default)))),
            pressed:  Some(paint(press_face, active_ink, edge(active_edge(colors.borders.strong)))),
            disabled: Some(paint(Color::TRANSPARENT, self.disabled_control_ink(), None)),
            selected: contract
                .selection_owner()
                .map(|_| paint(selected_face, if destructive { rest_ink } else { colors.typography.primary }, edge(selected_edge))),
            focus:    Some(AppearanceStroke {
                color: self.button_focus_color(),
                width: self.focus_ring.focused_width,
            }),
        }
    }

    pub(crate) fn button_material_appearance_values(
        &self,
        contract: &crate::core::appearance::ButtonAppearanceContract,
    ) -> crate::core::appearance::ButtonAppearanceValues {
        use crate::core::{
            appearance::{AppearanceStroke, AppearanceSurface, ButtonAppearanceMetrics, ButtonAppearanceValues, ButtonPaintValues},
            layout::Padding,
            paint::{ColorStop, GradientDef, GradientKind, SurfaceGradient},
        };

        let paint = |state| {
            let chrome = self.control_chrome(ControlChromeCategory::RaisedClickable, state, ControlValidationState::Neutral);
            chrome.fill.map(|fill| ButtonPaintValues {
                surface:       AppearanceSurface::Solid(fill),
                radius:        chrome.radius,
                content_color: chrome.content_color,
                underlay:      None,
                border:        Some(AppearanceStroke {
                    color: chrome.border_color,
                    width: chrome.border_width,
                }),
                overlay:       None,
            })
        };
        let resting = paint(ControlChromeState::Idle).map(|mut paint| {
            let colors = if self.is_dark {
                [0x454545, 0x404040, 0x393939, 0x323232]
            } else {
                [0xF1F1F1, 0xEAEAEA, 0xE4E4E4, 0xD5D5D5]
            };
            paint.surface = AppearanceSurface::Gradient(
                SurfaceGradient::new(GradientDef {
                    kind:  GradientKind::Linear,
                    stops: [0.0, 0.18, 0.74, 1.0]
                        .into_iter()
                        .zip(colors)
                        .map(|(offset, color)| ColorStop {
                            offset,
                            color: Color::from_hex(color),
                        })
                        .collect(),
                    p0:    (0.5, 0.0),
                    p1:    (0.5, 1.0),
                })
                .expect("default Button satin gradient is valid"),
            );
            paint.border = None;
            paint
        });
        let focused = self.control_chrome(ControlChromeCategory::RaisedClickable, ControlChromeState::Focused, ControlValidationState::Neutral);
        ButtonAppearanceValues {
            metrics: Some(ButtonAppearanceMetrics {
                padding: Padding::symmetric(self.geometry.button.padding_x, self.geometry.button.padding_y),
            }),
            resting,
            hovered: paint(ControlChromeState::Hovered),
            pressed: paint(ControlChromeState::Pressed),
            disabled: paint(ControlChromeState::Disabled),
            selected: contract.selection_owner().and_then(|_| paint(ControlChromeState::Selected)),
            focus: Some(AppearanceStroke {
                color: focused.focus_color,
                width: focused.focus_width,
            }),
        }
    }

    /// Construct the stock Dark theme with [`DensityMode::Regular`].
    pub fn dark() -> Self {
        Self::dark_with_density(DensityMode::Regular)
    }

    /// Construct the stock Dark theme for an explicit density.
    ///
    /// Geometry, typography and spacing use the stock Dark measurements for
    /// the requested density. Intermediate30 keeps its independent recipe.
    /// Button material defaults to Standard.
    pub fn dark_with_density(density: DensityMode) -> Self {
        let typography = graphite::desktop_typography(density);

        Self {
            density,
            button_material_policy: ButtonMaterialPolicy::Standard,
            geometry: graphite::geometry(density, &typography),
            typography,
            colors: ColorSpec::dark(),
            interaction: InteractionSpec::default(),
            styles: StyleSpec::default(),
            spacing: graphite::spacing(density),
            padding: graphite::padding(density),
            borders: BorderSpec::default(),
            radii: RadiusSpec::default(),
            scrollbar_geom: ScrollbarGeometrySpec::default(),
            list_geom: graphite::list_geometry(density),
            shadows: ShadowSpec {
                input_inner_alpha: 0.0,
                textarea_inner_alpha: 0.0,
                popup_blur: 16.0,
                popup_offset_y: 6.0,
                popup_alpha: 0.60,
                tooltip_alpha: 0.0,
                ..ShadowSpec::default()
            },
            focus_ring: FocusRingSpec::for_theme(true),
            tooltip: TooltipSpec::default(),
            is_dark: true,
        }
    }

    /// Construct the stock Light theme with [`DensityMode::Regular`].
    pub fn light() -> Self {
        Self::light_with_density(DensityMode::Regular)
    }

    /// Construct the stock Light theme for an explicit density.
    ///
    /// Geometry uses the default typography. Spacing and list geometry use the
    /// requested density. Button material defaults to Standard, and the other
    /// fields use their stock values.
    pub fn light_with_density(density: DensityMode) -> Self {
        let typography = TypographySpec::default();

        Self {
            density,
            button_material_policy: ButtonMaterialPolicy::Standard,
            geometry: GeometrySpec::for_density(density, &typography),
            typography,
            colors: ColorSpec::light(),
            interaction: InteractionSpec::default(),
            styles: StyleSpec::default(),
            spacing: SpacingSpec::for_density(density),
            padding: PaddingSpec::default(),
            borders: BorderSpec::default(),
            radii: RadiusSpec::default(),
            scrollbar_geom: ScrollbarGeometrySpec::default(),
            list_geom: ListGeometrySpec::for_density(density),
            shadows: ShadowSpec::default(),
            focus_ring: FocusRingSpec::for_theme(false),
            tooltip: TooltipSpec::default(),
            is_dark: false,
        }
    }

    /// Return the stored palette flag used by stock construction and toggling.
    ///
    /// Changing public color fields does not recompute this flag.
    pub fn is_dark(&self) -> bool {
        self.is_dark
    }

    /// Rebuild this value with the opposite stock palette.
    ///
    /// Preserves the selected density and Button material policy. All other fields
    /// are recreated by the stock constructor, including typography and colors.
    /// The application retains live publication and invalidation responsibility.
    pub fn toggle(&mut self) {
        let density = self.density;
        let button_material_policy = self.button_material_policy;

        *self = if self.is_dark { Self::light_with_density(density) } else { Self::dark_with_density(density) };
        self.button_material_policy = button_material_policy;
    }

    /// Store the density and rebuild its geometry, spacing and list geometry.
    ///
    /// The stock Dark typography metrics and pane padding follow the preset when
    /// they match the previous stock recipe. Divergent typography and padding
    /// values remain authored. Geometry uses the resulting typography. The
    /// application applies these inputs through its existing publication path.
    pub fn set_density(&mut self, density: DensityMode) {
        if self.is_dark {
            // SPEC-HAL-012 INV-012-DESKTOP-METRICS. Compare before rebuilding so
            // a supplied value does not acquire stock ownership on a density change.
            let previous = graphite::desktop_typography(self.density);
            let next = graphite::desktop_typography(density);
            macro_rules! stock_metric {
                ($($field:ident),+ $(,)?) => { $(
                    if self.typography.$field == previous.$field {
                        self.typography.$field = next.$field;
                    }
                )+ };
            }
            stock_metric!(font_size, input_font_size, line_height, caret_thickness);
            if self.padding.m == graphite::padding(self.density).m {
                self.padding.m = graphite::padding(density).m;
            }
            self.geometry = graphite::geometry(density, &self.typography);
            self.spacing = graphite::spacing(density);
            self.list_geom = graphite::list_geometry(density);
            self.density = density;
            return;
        }
        self.density = density;
        self.geometry = GeometrySpec::for_density(density, &self.typography);
        self.spacing = SpacingSpec::for_density(density);
        self.list_geom = ListGeometrySpec::for_density(density);
    }

    /// Select an input perimeter color and width from the supplied flags.
    ///
    /// Error takes precedence and uses width 1. Capture uses the configured capture
    /// color and width, followed by focus and then the default border at width 1.
    /// The caller supplies state from its actual focus and capture owner.
    pub fn control_border(&self, focused: bool, captured: bool, error: bool) -> (Color, f32) {
        if error {
            (self.colors.semantic.error, 1.0)
        } else if captured {
            (self.focus_ring.capture_color, self.focus_ring.captured_width)
        } else if focused {
            (self.colors.borders.focus, self.focus_ring.focused_width)
        } else {
            (self.colors.borders.default, 1.0)
        }
    }

    /// Return the requested radius for a round shape, or `requested.min(2.0)` otherwise.
    ///
    /// The current helper applies the same cap for every supplied category.
    pub fn chrome_radius(&self, category: ControlChromeCategory, requested: f32, is_round: bool) -> f32 {
        let _ = category;
        if is_round { requested } else { requested.min(2.0) }
    }

    /// Build chrome values for the supplied category, state and validation result.
    ///
    /// Validation replaces the perimeter color. Focused and captured states use the
    /// corresponding configured widths, while other states use `borders.b1`. The
    /// returned corner radius is `radii.r0`.
    ///
    /// Recessed editable capture uses `focus_ring.capture_color` for its cue color.
    /// Other cue colors use `colors.borders.focus`. The consumer supplies qualified
    /// state and paints the values under its existing input and rendering ownership.
    pub fn control_chrome(&self, category: ControlChromeCategory, state: ControlChromeState, validation: ControlValidationState) -> ControlChromeSpec {
        let co = self.colors.controls;
        let su = self.colors.surfaces;
        let bo = self.colors.borders;
        let ac = self.colors.accents;
        let ty = self.colors.typography;
        let li = self.colors.list;

        // Scope the input capture color to editable chrome; BinarySelector
        // also uses Captured for an armed pointer press.
        let focus_color = match (category, state) {
            (ControlChromeCategory::RecessedEditable, ControlChromeState::Captured) => self.focus_ring.capture_color,
            _ => bo.focus,
        };

        // Focused and captured states use their configured cue widths.
        // Other states use the configured ordinary border width.
        let width = match state {
            ControlChromeState::Captured => self.focus_ring.captured_width,
            ControlChromeState::Focused => self.focus_ring.focused_width,
            _ => self.borders.b1,
        };

        let (fill, border_color, content_color, focus_style) = match category {
            ControlChromeCategory::RaisedClickable => {
                let fs = ControlFocusStyle::HairlineRing;
                match state {
                    ControlChromeState::Idle => (Some(co.background), co.border, co.text, fs),
                    ControlChromeState::Hovered => (Some(co.background_hover), co.border_hover, co.text, fs),
                    ControlChromeState::Pressed => (Some(co.background_pressed), co.border_hover, co.text, fs),
                    ControlChromeState::Focused | ControlChromeState::Captured => (Some(co.background), bo.focus, co.text, fs),
                    ControlChromeState::Disabled => (Some(co.background), bo.subtle, ty.muted, fs),
                    ControlChromeState::Selected => (Some(ac.primary), ac.primary, ty.inverse, fs),
                }
            }
            ControlChromeCategory::RecessedEditable => {
                let fs = ControlFocusStyle::BorderShift;
                match state {
                    ControlChromeState::Focused | ControlChromeState::Captured => (Some(su.content), focus_color, ty.primary, fs),
                    ControlChromeState::Disabled => (Some(su.content), bo.subtle, ty.muted, fs),
                    // Idle, Hovered, Pressed, Selected rest at the recessed
                    // editable surface (inputs do not hover-fill).
                    _ => (Some(su.content), bo.default, ty.primary, fs),
                }
            }
            ControlChromeCategory::BinarySelector => {
                let fs = ControlFocusStyle::HairlineRing;
                match state {
                    ControlChromeState::Idle => (Some(su.content), bo.default, ty.primary, fs),
                    ControlChromeState::Hovered => (Some(su.level2), bo.default, ty.primary, fs),
                    ControlChromeState::Pressed => (Some(su.level3), bo.default, ty.primary, fs),
                    ControlChromeState::Focused | ControlChromeState::Captured => (Some(su.content), bo.focus, ty.primary, fs),
                    ControlChromeState::Disabled => (Some(su.content), bo.subtle, ty.muted, fs),
                    ControlChromeState::Selected => (Some(ac.primary), ac.primary, ty.inverse, fs),
                }
            }
            ControlChromeCategory::TrackRange => {
                let fs = ControlFocusStyle::IndicatorStroke;
                match state {
                    ControlChromeState::Idle => (Some(su.content), bo.default, ty.primary, fs),
                    ControlChromeState::Hovered => (Some(ac.hover), bo.default, ty.primary, fs),
                    ControlChromeState::Pressed | ControlChromeState::Selected => (Some(ac.primary), bo.default, ty.primary, fs),
                    ControlChromeState::Focused | ControlChromeState::Captured => (Some(su.content), bo.focus, ty.primary, fs),
                    ControlChromeState::Disabled => (Some(su.content), bo.subtle, ty.muted, fs),
                }
            }
            ControlChromeCategory::SectionContainer => {
                let fs = ControlFocusStyle::None;
                match state {
                    ControlChromeState::Disabled => (Some(su.level1), bo.subtle, ty.muted, fs),
                    ControlChromeState::Selected => (Some(li.row_selected), bo.subtle, ty.primary, fs),
                    // Idle, Hovered, Pressed, Focused, Captured: static chrome.
                    _ => (Some(su.level1), bo.subtle, ty.primary, fs),
                }
            }
        };

        // Validation replaces only the perimeter color.
        let border_color = match validation {
            ControlValidationState::Error if self.is_dark && self.colors.semantic.error == Color::from_hex(graphite::CRITICAL) => Color::from_hex(graphite::ERROR_EDGE),
            ControlValidationState::Warning if self.is_dark && self.colors.semantic.warning == Color::from_hex(graphite::WARNING) => Color::from_hex(graphite::WARNING_EDGE),
            ControlValidationState::Error => self.colors.semantic.error,
            ControlValidationState::Warning => self.colors.semantic.warning,
            ControlValidationState::Success => self.colors.semantic.success,
            ControlValidationState::Neutral => border_color,
        };

        ControlChromeSpec {
            fill,
            border_color,
            border_width: width,
            radius: self.radii.r0,
            content_color,
            focus_style,
            focus_color,
            focus_width: width,
        }
    }
}

impl Default for Theme {
    /// Return the stock Dark theme at Regular density with Standard Button material.
    fn default() -> Self {
        // SPEC-HAL-012 INV-012-GRAPHITE-DEFAULT also supplies the ordinary App configuration.
        Self::dark()
    }
}

#[cfg(test)]
mod tests {
    use super::TypographySpec;
    use crate::core::text_engine::compute_control_text_baseline_y;

    #[test]
    fn desktop_dark_is_the_ordinary_application_default() {
        use super::{ButtonMaterialPolicy, Color, ControlChromeState, DensityMode, Theme};
        use crate::core::{
            app::AppConfig,
            appearance::{AppearanceSurface, ButtonAppearanceContract},
        };

        let theme = Theme::default();
        assert_eq!(theme, Theme::dark());
        assert_eq!(theme.density, DensityMode::Regular);
        assert_eq!(theme.button_material_policy, ButtonMaterialPolicy::Standard);
        assert_eq!(AppConfig::default().theme, theme);
        assert_eq!(AppConfig::new("Default").theme, theme);
        assert_eq!(AppConfig::new("Dark").with_theme(Theme::dark()).theme, theme);
        assert_eq!(AppConfig::new("Light").with_theme(Theme::light()).theme, Theme::light());
        let mut optical = Theme::dark();
        optical.button_material_policy = ButtonMaterialPolicy::SdfV3;
        assert_eq!(AppConfig::new("Optical").with_theme(optical.clone()).theme, optical);

        let c = &theme.colors;
        for (role, encoded) in [
            (c.surfaces.base0, 0x111213),
            (c.surfaces.chrome, 0x1c1d1f),
            (c.borders.subtle, 0x2c2e30),
            (c.surfaces.content, 0x17181a),
            (c.surfaces.level1, 0x26282a),
            (c.controls.background, 0x3b3d40),
            (c.controls.background_hover, 0x474a4d),
            (c.controls.background_pressed, 0x2a2c2e),
            (c.borders.highlight, 0x3d3f42),
            (c.borders.strong, 0x4b4e51),
            (c.controls.border_hover, 0x6c7074),
            (theme.track_well_lip(), 0x45484b),
            (theme.inactive_track_color(), 0x151617),
            (theme.checkbox_recipe(0.0, 0.0, 0.0, false).edge, 0x7a7e82),
            (theme.slider_track_recipe().unwrap().thumb, 0xd5d8da),
            (theme.slider_track_recipe().unwrap().thumb_hover, 0xf0f2f3),
            (theme.slider_track_recipe().unwrap().thumb_indicator, 0x111213),
            (theme.slider_track_recipe().unwrap().thumb_edge, 0x45484b),
            (c.accents.primary, 0x9a9fa3),
            (c.borders.focus, 0x86c1dc),
            (c.typography.primary, 0xe3e5e7),
            (c.typography.secondary, 0xa6aaae),
            (c.typography.muted, 0x7b7f83),
            (c.typography.inverse, 0xffffff),
            (c.list.row_selected, 0x3c4247),
            (c.list.row_selected_inactive, 0x3c4247),
            (c.list.selection_indicator, 0xd5d8da),
            (theme.text_selection_color(), 0x3f6a80),
            (theme.menu_edge(), 0x62666a),
        ] {
            assert_eq!(role, Color::from_hex(encoded));
        }
        assert_eq!(theme.field_caption_color(false), c.typography.secondary);
        assert_eq!(theme.field_caption_color(true), Color::from_hex(0x5c5f62));
        assert_eq!(Theme::light().field_caption_color(false), Theme::light().colors.typography.primary);
        assert_eq!((c.icons.file, c.icons.folder), (c.icons.primary, c.icons.primary));
        assert_eq!(c.list.row_background, Color::from_hex(0x212224));
        assert_eq!(c.list.row_background_alt, Color::from_hex(0x242527));
        assert_eq!(c.list.header_background, c.surfaces.level2);
        for (state, face, edge) in [
            (ControlChromeState::Idle, 0x1b1c1e, 0x505357),
            (ControlChromeState::Hovered, 0x1b1c1e, 0x7a7e82),
            (ControlChromeState::Pressed, 0x141516, 0x505357),
            (ControlChromeState::Focused, 0x161718, 0x86c1dc),
            (ControlChromeState::Captured, 0x161718, 0xd5d8da),
            (ControlChromeState::Disabled, 0x242527, 0x36383a),
        ] {
            let chrome = theme.ordinary_input_chrome(state).chrome;
            assert_eq!(chrome.fill, Some(Color::from_hex(face)));
            assert_eq!(chrome.border_color, Color::from_hex(edge));
        }
        let button = theme.button_appearance_values(&ButtonAppearanceContract::standard());
        for (paint, face, edge) in [
            (button.resting, c.controls.background, 0x56595d),
            (button.hovered, c.controls.background_hover, 0x6c7074),
            (button.pressed, c.controls.background_pressed, 0x56595d),
            (button.disabled, Color::from_hex(0x2d2f31), 0x3a3c3f),
        ] {
            let paint = paint.unwrap();
            assert!(matches!(paint.surface, AppearanceSurface::Solid(color) if color == face));
            assert_eq!(paint.border.unwrap().color, Color::from_hex(edge));
            assert_eq!(paint.radius, 2.0);
        }
        assert!(theme.control_contact_shadow().is_none());
        assert!(Theme::light().control_contact_shadow().is_some());
    }

    #[test]
    fn graphite_preserves_relevant_overrides_without_changing_other_owners() {
        use super::{Color, ControlChromeState, Theme};

        let mut theme = Theme::default();
        let authored = Color::from_hex(0x754b20);
        theme.colors.surfaces.content = authored;
        let input = theme.ordinary_input_chrome(ControlChromeState::Idle);
        assert_eq!(input.chrome.fill, Some(authored));
        assert!(theme.input_surface_recipe(&input).is_none());
        assert!(theme.data_view_band_recipe().is_some());
        theme.colors.list.header_background = authored;
        assert!(theme.data_view_band_recipe().is_none());
        theme.colors.borders.focus = authored;
        assert!(!theme.ordinary_control_focus());
        assert_eq!(theme.ordinary_input_chrome(ControlChromeState::Focused).chrome.border_color, authored);
        theme.shadows.tooltip_alpha = 0.19;
        assert_eq!(theme.tooltip_shadow(true).2, 0.19);
    }

    #[test]
    fn srgb_hex_stock_input_admission_keeps_custom_colors_distinct() {
        use super::{ControlChromeState, Theme};
        for theme in [Theme::light(), Theme::dark()] {
            for state in [
                ControlChromeState::Idle,
                ControlChromeState::Focused,
                ControlChromeState::Captured,
                ControlChromeState::Disabled,
            ] {
                assert!(theme.input_surface_recipe(&theme.input_chrome(state)).is_some());
            }
            let mut custom = theme.input_chrome(ControlChromeState::Idle);
            custom.affordance.r = f32::from_bits(custom.affordance.r.to_bits() + 1);
            assert!(theme.input_surface_recipe(&custom).is_none(), "no fuzzy custom-color admission");
            let mut custom = theme.input_chrome(ControlChromeState::Idle);
            let fill = custom.chrome.fill.as_mut().unwrap();
            fill.r = f32::from_bits(fill.r.to_bits() + 1);
            assert!(theme.input_surface_recipe(&custom).is_none());
        }
    }

    #[test]
    fn bounded_control_default_baseline_placement() {
        let typography = TypographySpec::default();
        let control_height = 24.0;
        let ascent = 12.5;
        let descent = 3.25;
        let baseline = compute_control_text_baseline_y(control_height, ascent, descent, typography.baseline_offset);
        let top_gap = baseline - ascent;
        let bottom_gap = control_height - (baseline + descent);

        if cfg!(target_arch = "wasm32") {
            assert_eq!(typography.baseline_offset, 0.0);
            assert_eq!(top_gap, bottom_gap);
        } else {
            assert_eq!(typography.baseline_offset, -1.0);
            assert_eq!(bottom_gap - top_gap, 2.0);
        }
    }
}
