// RFC-HAL-307: Gauge Widget — Radial Arc Meter

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT};
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::utils::id::WidgetInternalId;
use std::sync::Arc;

/// RFC-HAL-307: Gauge configuration.
pub struct GaugeConfig {
    /// Minimum value. Default: 0.0.
    pub min: f64,
    /// Maximum value. Default: 100.0.
    pub max: f64,
    /// Fill origin value. Fill arc extends FROM origin
    /// TOWARD the current value. Default: min.
    pub origin: f64,
    /// Arc sweep in degrees. Range: (0, 360]. Default: 270.
    pub arc_degrees: f32,
    /// Colored zones on the arc track. Maximum 4.
    pub zones: Vec<GaugeZone>,
    /// Display mode. Default: Fill.
    pub mode: GaugeMode,
    /// Show numeric value text. Default: true.
    pub show_value: bool,
    /// Value formatter. Default: "{:.0}".
    pub formatter: Option<Arc<dyn Fn(f64) -> String>>,
    /// Label below the value text. Default: None.
    pub label: Option<String>,
    /// Track thickness as fraction of radius. Default: 0.15.
    pub thickness: f32,
    /// Track background color. None = theme border subtle.
    pub track_color: Option<Color>,
    /// Fill arc color. None = theme accent primary.
    pub fill_color: Option<Color>,
    /// Fill rendering style. Default: Solid.
    pub fill_style: GaugeFillStyle,
}

impl Default for GaugeConfig {
    fn default() -> Self {
        Self {
            min: 0.0,
            max: 100.0,
            origin: 0.0,
            arc_degrees: 270.0,
            zones: Vec::new(),
            mode: GaugeMode::Fill,
            show_value: true,
            formatter: None,
            label: None,
            thickness: 0.15,
            track_color: None,
            fill_color: None,
            fill_style: GaugeFillStyle::Solid,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum GaugeFillStyle {
    /// Solid fill color overlaid on zones.
    #[default]
    Solid,
    /// Filled region shows zones at full brightness,
    /// unfilled region dimmed to 30%. No fill_color used.
    ZoneColored,
    /// Fill interpolates from fill_color toward zone color.
    ValueLerp,
    /// Fill ramps from transparent at origin to full
    /// intensity at the current value.
    IntensityRamp,
}

pub struct GaugeZone {
    pub start: f64,
    pub end: f64,
    pub color: Color,
}

#[derive(Clone, Copy, PartialEq)]
pub enum GaugeMode {
    Fill,
    Needle,
}

pub struct Gauge {
    id: WidgetInternalId,
    config: GaugeConfig,
    /// Current value (prop, set by consumer).
    value: f64,
    /// Display value (set by with_value, used in paint).
    display_value: f64,
}

impl Gauge {
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            config: GaugeConfig::default(),
            value: 0.0,
            display_value: 0.0,
        }
    }

    pub fn with_config(mut self, config: GaugeConfig) -> Self {
        self.config = config;
        self
    }

    /// Set value (builder). Sets both value and display_value
    /// so the gauge renders at this position immediately.
    pub fn with_value(mut self, value: f64) -> Self {
        let clamped = value.clamp(self.config.min, self.config.max);
        self.value = clamped;
        self.display_value = clamped;
        self
    }

    /// Update current value. Widget eases toward it.
    pub fn set_value(&mut self, value: f64) {
        self.value = value.clamp(self.config.min, self.config.max);
    }

    /// Map a value to normalized [0, 1] within the value range.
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
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[crate::core::widget_tree::NodeId],
    ) -> LayoutResult {
        // INV-307-4: Square layout. Use min dimension.
        let size = constraints.max_width.min(constraints.max_height);
        LayoutResult::fit(Size::new(size, size))
    }

    fn paint(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        _children: &[crate::core::widget_tree::NodeId],
    ) {
        let cfg = &self.config;
        let display_val = self.display_value;

        // Compute normalized fill position
        let fill = self.normalize(display_val);
        let origin_fill = self.normalize(if cfg.origin < cfg.min {
            cfg.min
        } else {
            cfg.origin
        });

        if cfg.origin != cfg.min {
            eprintln!(
                "BIDIR: value={:.2} fill={:.4} origin_fill={:.4}",
                display_val, fill, origin_fill
            );
        }

        // Arc angles: convert degrees to normalized [0, 1]
        let sweep_norm = cfg.arc_degrees / 360.0;
        // Arc is centered with gap at bottom.
        // For 270°: gap=90° centered at bottom (180°).
        // Gap spans 135° to 225°. Arc starts at 225° = 225/360 = 0.625.
        // Formula: (360 - arc) / 2 / 360 + 0.5 then % 1.0
        let start_norm = if cfg.arc_degrees >= 360.0 {
            0.0
        } else {
            ((360.0 - cfg.arc_degrees) / 2.0 / 360.0 + 0.5) % 1.0
        };

        // Colors
        let track_color = cfg.track_color.unwrap_or(cx.theme.colors.borders.subtle);
        let fill_color = cfg.fill_color.unwrap_or(cx.theme.colors.accents.primary);

        // Build zone array (max 4)
        let zone_count = cfg.zones.len().min(4) as u32;
        let mut zones = [(0.0f32, 0.0f32, [0.0f32; 4]); 4];
        for (i, zone) in cfg.zones.iter().take(4).enumerate() {
            zones[i] = (
                self.normalize(zone.start),
                self.normalize(zone.end),
                [zone.color.r, zone.color.g, zone.color.b, zone.color.a],
            );
        }

        let mode = match cfg.mode {
            GaugeMode::Fill => 0u32,
            GaugeMode::Needle => 1u32,
        };

        let fill_style = match cfg.fill_style {
            GaugeFillStyle::Solid => 0u32,
            GaugeFillStyle::ZoneColored => 1u32,
            GaugeFillStyle::ValueLerp => 2u32,
            GaugeFillStyle::IntensityRamp => 3u32,
        };

        // Background rect for LCD text AA (INV-BG-TEXT-COHERENCE).
        // RadialGauge pipeline doesn't participate in BG prepass.
        cx.scene.push_rect(
            rect,
            cx.theme.colors.surfaces.level1,
            LAYER_CONTENT - 1,
            None,
        );

        // Push the radial gauge primitive
        cx.scene.push_radial_gauge(
            rect,
            fill,
            cfg.thickness,
            track_color,
            fill_color,
            start_norm,
            sweep_norm,
            origin_fill,
            mode,
            fill_style,
            zone_count,
            zones,
            LAYER_CONTENT,
            None,
        );

        // Value text
        if cfg.show_value {
            let text = if let Some(ref fmt) = cfg.formatter {
                fmt(display_val)
            } else {
                format!("{:.0}", display_val)
            };
            let run = cx.text_engine.shape(&text, 18.0);
            let text_x = rect.x + (rect.width - run.width) * 0.5;
            let text_y = rect.y + rect.height * 0.5 - run.height * 0.5;
            cx.text_engine.draw(
                &run,
                text_x,
                text_y,
                cx.theme.colors.typography.primary,
                cx.scene,
            );

            // Label below value
            if let Some(ref label) = cfg.label {
                let label_run = cx.text_engine.shape(label, 12.0);
                let label_x = rect.x + (rect.width - label_run.width) * 0.5;
                let label_y = text_y + run.height + 4.0;
                cx.text_engine.draw(
                    &label_run,
                    label_x,
                    label_y,
                    cx.theme.colors.typography.secondary,
                    cx.scene,
                );
            }
        }
    }

    fn update(&mut self, _dt: f32) {
        // Projection-only: display_value set by with_value()
    }

    fn needs_animation(&self) -> bool {
        true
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
