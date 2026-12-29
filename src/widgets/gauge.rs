//! Radial numeric display and the value/configuration types shared with LinearGauge.
//!
//! The caller supplies raw configuration and values; paint projects the current
//! stored display value through the existing radial-gauge scene primitive.
//! Setters are immediate and do not own tree invalidation or data sampling.
//! SPEC-HAL-307 is the Draft design context, not a claim that its easing,
//! validation or interaction proposals are implemented here.

use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::{Color, LAYER_CONTENT},
        widget::{LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
    },
    utils::id::WidgetInternalId,
};
use std::sync::Arc;

const DEFAULT_GAUGE_SIZE: f32 = 160.0;

/// Caller-owned inputs for a radial [`Gauge`], with no constructor validation.
///
/// Defaults describe a 0–100 meter with origin 0, a 270-degree arc, thickness
/// 0.15, no zones, fill mode and visible value text. Optional labels, formatters
/// and color overrides are absent; ticks, pointer and continuous-frame demand
/// are off. Changing one field does not synchronize or normalize other fields.
pub struct GaugeConfig {
    /// Lower value bound used by setters and paint normalization; defaults to 0.
    pub min: f64,

    /// Upper value bound used by setters and paint normalization; defaults to 100.
    pub max: f64,

    /// Value-space start of the fill arc, extending toward the current value.
    /// Defaults to 0 independently of `min`; paint normalizes it into the range.
    pub origin: f64,

    /// Raw arc sweep in degrees, defaulting to 270; no range check is performed.
    pub arc_degrees: f32,

    /// Value-space zones, empty by default. Radial paint forwards only the first
    /// four in order and normalizes their endpoints, without sorting, validation
    /// or a requirement that they tile the range. Extra zones remain stored.
    pub zones: Vec<GaugeZone>,

    /// Radial fill or needle-wedge mode; defaults to [`GaugeMode::Fill`].
    pub mode: GaugeMode,

    /// Paint the formatted value and, when present, its label; defaults to true.
    pub show_value: bool,

    /// Optional formatter receiving the stored display value at paint time.
    /// Defaults to `None`, which formats the value with `"{:.0}"`.
    pub formatter: Option<Arc<dyn Fn(f64) -> String>>,

    /// Optional owned caption below the value, painted only when `show_value`
    /// is true. Defaults to `None`.
    pub label: Option<String>,

    /// Raw track thickness as a fraction of radius; defaults to 0.15.
    pub thickness: f32,

    /// Track override; `None` resolves the theme's gauge track color at paint.
    pub track_color: Option<Color>,

    /// Optional slab behind the radial primitive. `None`, the default, emits no
    /// slab and leaves the parent surface visible.
    pub background_color: Option<Color>,

    /// Positive-direction fill override; `None` resolves the theme gauge fill.
    pub fill_color: Option<Color>,

    /// Fill override below the origin for styles that use direction colors.
    /// Defaults to `None`, falling back to the resolved positive fill color.
    pub fill_color_negative: Option<Color>,

    /// Radial fill recipe; defaults to [`GaugeFillStyle::Solid`].
    pub fill_style: GaugeFillStyle,

    /// Raw tick configuration; its default has no divisions or labels.
    pub tick_marks: GaugeTickMarks,

    /// Add the radial pointer at the value position over the selected mode and
    /// fill style; defaults to false.
    pub show_pointer: bool,

    /// Request ordinary continuous frames through `needs_animation`.
    /// Defaults to false; this does not sample data or interpolate values.
    pub live: bool,
}

impl Default for GaugeConfig {
    fn default() -> Self {
        Self {
            min:                 0.0,
            max:                 100.0,
            origin:              0.0,
            arc_degrees:         270.0,
            zones:               Vec::new(),
            mode:                GaugeMode::Fill,
            show_value:          true,
            formatter:           None,
            label:               None,
            thickness:           0.15,
            track_color:         None,
            background_color:    None,
            fill_color:          None,
            fill_color_negative: None,
            fill_style:          GaugeFillStyle::Solid,
            tick_marks:          GaugeTickMarks::default(),
            show_pointer:        false,
            live:                false,
        }
    }
}

/// Raw tick and label inputs shared by radial and linear gauges.
///
/// The radial renderer interprets lengths as fractions of radius. The linear
/// painter scales them by its current bar thickness, with minimum lengths of
/// 6 logical units for major ticks and 3 for minor ticks. Shared storage does
/// not imply identical geometry or validation in both painters.
pub struct GaugeTickMarks {
    /// Number of major intervals; defaults to 0, disabling ticks. Four divisions
    /// describe positions at 0%, 25%, 50%, 75% and 100% before renderer edge rules.
    pub major_divisions: u32,

    /// Number of minor ticks per major interval; defaults to 0.
    pub minor_per_major: u32,

    /// Paint major-position value labels when divisions are nonzero; defaults
    /// to false. Label placement is specific to the radial or linear painter.
    pub show_labels: bool,

    /// Major length factor, interpreted by the selected painter; defaults to 0.08.
    pub major_length: f32,

    /// Minor length factor, interpreted by the selected painter; defaults to 0.04.
    pub minor_length: f32,
}

impl Default for GaugeTickMarks {
    fn default() -> Self {
        Self {
            major_divisions: 0,
            minor_per_major: 0,
            show_labels:     false,
            major_length:    0.08,
            minor_length:    0.04,
        }
    }
}

/// Radial fill-color recipes, with [`Self::Solid`] as the default.
///
/// These describe the current radial shader in fill mode. LinearGauge retains
/// the same enum but specializes only `ZoneColored`; its other styles use the
/// ordinary uniform fill. Needle geometry is selected separately by [`GaugeMode`].
#[derive(Clone, Copy, PartialEq, Default)]
pub enum GaugeFillStyle {
    /// Use the resolved direction color in the filled span and track outside it.
    #[default]
    Solid,

    /// Use the arc-position zone color, or track where no zone matches, within
    /// the filled span. The unfilled span uses track, without zone dimming.
    ZoneColored,

    /// Blend the positive fill toward the current arc-position zone/track color
    /// using arc position as the blend factor; use track outside the filled span.
    ValueLerp,

    /// Blend track toward the direction fill from 0.3 at origin toward 1 at the
    /// value. This is a color blend, not a transparent endpoint. Normalized fill
    /// spans at most 0.001 use track instead of calculating the ramp.
    IntensityRamp,

    /// Blend track toward the positive fill from 1 at origin toward 0.3 at the
    /// value, including below-origin fills. Normalized fill spans at most 0.001
    /// keep the full fill color; this does not create a transparent endpoint.
    IntensityRampReverse,
}

/// Caller-supplied value-space endpoints and color for one gauge zone.
///
/// Endpoints are not checked, sorted or required to be disjoint or to tile the
/// range. Radial paint uses the first four zones; linear paint traverses all.
#[derive(Clone)]
pub struct GaugeZone {
    /// Raw value-space start, normalized by the selected painter.
    pub start: f64,

    /// Raw value-space end, normalized by the selected painter.
    pub end: f64,

    /// Zone color passed to the selected painter's zone recipe.
    pub color: Color,
}

/// Shared mode selection with painter-specific geometry.
#[derive(Clone, Copy, PartialEq)]
pub enum GaugeMode {
    /// Radial origin-to-value filled arc, or the ordinary linear filled bar.
    Fill,

    /// Radial needle wedge over the zone scale. LinearGauge instead adds a thin
    /// marker while retaining its normal origin-to-value fill.
    Needle,
}

/// Non-hit-testable radial display of an explicitly supplied numeric value.
///
/// Both stored values change immediately through the value setters; Update
/// neither eases nor samples them. Paint submits the existing radial primitive
/// and optional text. Layout is square, with a default size of 160 logical units
/// adjusted by the current constraints. The widget adds no input or value events.
/// Its `live` configuration requests ordinary animation frames only.
pub struct Gauge {
    /// Stable identity allocated by this widget's constructor.
    id: WidgetInternalId,

    /// Owned raw configuration, interpreted by layout and paint.
    config: GaugeConfig,

    /// Consumer value, clamped only when a value setter is called.
    value: f64,

    /// Immediate paint value written alongside `value` by both value setters.
    display_value: f64,
}

impl Gauge {
    /// Create a fresh identity, default configuration and both stored values at 0.
    pub fn new() -> Self {
        Self {
            id:            WidgetInternalId::new(),
            config:        GaugeConfig::default(),
            value:         0.0,
            display_value: 0.0,
        }
    }

    /// Replace the owned raw configuration without changing or reclamping either
    /// stored value. This does not independently invalidate the tree or schedule
    /// a frame.
    pub fn with_config(mut self, config: GaugeConfig) -> Self {
        self.config = config;
        self
    }

    /// Clamp a value to the current bounds and immediately store it for both
    /// consumer state and paint. No easing, callback or independent tree/frame
    /// scheduling occurs.
    ///
    /// # Panics
    ///
    /// Like [`f64::clamp`], panics if `min > max` or either bound is NaN.
    pub fn with_value(mut self, value: f64) -> Self {
        let clamped = value.clamp(self.config.min, self.config.max);
        self.value = clamped;
        self.display_value = clamped;
        self
    }

    /// Immediately clamp and replace both stored values using the current
    /// configuration. This does not interpolate, emit an event or independently
    /// invalidate the tree or schedule a frame.
    ///
    /// # Panics
    ///
    /// Like [`f64::clamp`], panics if `min > max` or either bound is NaN.
    pub fn set_value(&mut self, value: f64) {
        let clamped = value.clamp(self.config.min, self.config.max);
        self.value = clamped;
        self.display_value = clamped;
    }

    /// Normalize into `[0, 1]`, using the start for a nonpositive numeric range.
    fn normalize(&self, value: f64) -> f32 {
        let range = self.config.max - self.config.min;

        if range <= 0.0 {
            return 0.0;
        }

        ((value - self.config.min) / range).clamp(0.0, 1.0) as f32
    }
}

impl WidgetDowncast for Gauge {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Gauge {
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[crate::core::widget_tree::NodeId]) -> LayoutResult {
        // INV-307-4: Square layout. Use min dimension.
        let max_size = match (constraints.max_width.is_finite(), constraints.max_height.is_finite()) {
            (true, true) => constraints.max_width.min(constraints.max_height),
            (true, false) => constraints.max_width,
            (false, true) => constraints.max_height,
            (false, false) => DEFAULT_GAUGE_SIZE,
        };
        let min_size = constraints.min_width.max(constraints.min_height);
        let size = DEFAULT_GAUGE_SIZE.min(max_size).max(min_size.min(max_size));

        LayoutResult::fit(Size::new(size, size))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[crate::core::widget_tree::NodeId]) {
        let cfg = &self.config;
        let display_val = self.display_value;

        // Compute normalized fill position
        let fill = self.normalize(display_val);
        let origin_fill = self.normalize(if cfg.origin < cfg.min { cfg.min } else { cfg.origin });

        // Arc angles: convert degrees to normalized [0, 1]
        let sweep_norm = cfg.arc_degrees / 360.0;
        // Arc is centered with gap at bottom.
        // For 270°: gap=90° centered at bottom (180°).
        // Gap spans 135° to 225°. Arc starts at 225° = 225/360 = 0.625.
        // Formula: (360 - arc) / 2 / 360 + 0.5 then % 1.0
        let start_norm = if cfg.arc_degrees >= 360.0 { 0.0 } else { ((360.0 - cfg.arc_degrees) / 2.0 / 360.0 + 0.5) % 1.0 };

        // Colors
        let track_color = cfg.track_color.unwrap_or(cx.theme.colors.gauge.track);
        let fill_color = cfg.fill_color.unwrap_or(cx.theme.colors.gauge.fill);
        let fill_color_negative = cfg.fill_color_negative.unwrap_or(fill_color);

        // Build zone array (max 4)
        let zone_count = cfg.zones.len().min(4) as u32;
        let mut zones = [(0.0f32, 0.0f32, [0.0f32; 4]); 4];

        for (i, zone) in cfg.zones.iter().take(4).enumerate() {
            zones[i] = (self.normalize(zone.start), self.normalize(zone.end), [zone.color.r, zone.color.g, zone.color.b, zone.color.a]);
        }

        let mut mode = match cfg.mode {
            GaugeMode::Fill => 0u32,
            GaugeMode::Needle => 1u32,
        };

        if cfg.show_pointer {
            mode |= 2;
        }

        let fill_style = match cfg.fill_style {
            GaugeFillStyle::Solid => 0u32,
            GaugeFillStyle::ZoneColored => 1u32,
            GaugeFillStyle::ValueLerp => 2u32,
            GaugeFillStyle::IntensityRamp => 3u32,
            GaugeFillStyle::IntensityRampReverse => 4u32,
        };

        // Optional background slab. Default is transparent/inherited; the
        // application surface or parent panel supplies the BG prepass primitive.
        if let Some(background_color) = cfg.background_color {
            cx.scene.push_rect(rect, background_color, LAYER_CONTENT, None);
        }

        // Tick mark params
        let tick = cx.theme.colors.gauge.tick;
        let tick_color = [tick.r, tick.g, tick.b, tick.a];

        // Push the radial gauge primitive
        cx.scene.push_radial_gauge(
            rect,
            fill,
            cfg.thickness,
            track_color,
            fill_color,
            fill_color_negative,
            start_norm,
            sweep_norm,
            origin_fill,
            mode,
            fill_style,
            zone_count,
            zones,
            cfg.tick_marks.major_divisions,
            cfg.tick_marks.minor_per_major,
            cfg.tick_marks.major_length,
            cfg.tick_marks.minor_length,
            tick_color,
            LAYER_CONTENT + 2,
            None,
        );

        // Value labels at major tick positions
        if cfg.tick_marks.show_labels && cfg.tick_marks.major_divisions > 0 {
            let font_size = 11.0;
            let center_x = rect.x + rect.width * 0.5;
            let center_y = rect.y + rect.height * 0.5;
            let label_radius = rect.width * 0.5 * 0.56;
            let first_label = if cfg.arc_degrees >= 360.0 - f32::EPSILON { 1 } else { 0 };

            for i in first_label..=cfg.tick_marks.major_divisions {
                let t = i as f64 / cfg.tick_marks.major_divisions as f64;
                let value = cfg.min + t * (cfg.max - cfg.min);

                let start_rad = start_norm * std::f32::consts::TAU;
                let angle_rad = start_rad + (t as f32) * sweep_norm * std::f32::consts::TAU;

                let lx = center_x + label_radius * angle_rad.sin();
                let ly = center_y - label_radius * angle_rad.cos();

                let label_text = if (cfg.max - cfg.min).abs() >= 10.0 { format!("{:.0}", value) } else { format!("{:.1}", value) };
                let run = cx.theme.ui_body(font_size).shape(cx.text_engine, &label_text);

                cx.text_engine
                    .draw(&run, lx - run.width * 0.5, ly - run.height * 0.5, cx.theme.colors.typography.secondary, LAYER_CONTENT + 3, cx.scene);
            }
        }

        // Value text
        if cfg.show_value {
            let text = if let Some(ref fmt) = cfg.formatter { fmt(display_val) } else { format!("{:.0}", display_val) };
            let run = cx.theme.ui_value(20.0).shape(cx.text_engine, &text);
            let text_x = rect.x + (rect.width - run.width) * 0.5;
            let text_y = rect.y + rect.height * 0.5 - run.height * 0.5;

            cx.text_engine
                .draw(&run, text_x, text_y, cx.theme.colors.typography.primary, LAYER_CONTENT + 3, cx.scene);

            // Label below value
            if let Some(ref label) = cfg.label {
                let label_run = cx.theme.ui_body(12.0).shape(cx.text_engine, label);
                let label_x = rect.x + (rect.width - label_run.width) * 0.5;
                let label_y = text_y + run.height + 4.0;

                cx.text_engine
                    .draw(&label_run, label_x, label_y, cx.theme.colors.typography.secondary, LAYER_CONTENT + 3, cx.scene);
            }
        }
    }

    fn update(&mut self, _dt: f32, _cx: &mut UpdateContext) {
        // Both value setters already synchronize display_value; no sampling or easing.
    }

    fn needs_animation(&self) -> bool {
        self.config.live
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "Gauge"
    }
}
