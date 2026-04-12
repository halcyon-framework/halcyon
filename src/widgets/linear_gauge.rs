// RFC-HAL-311: LinearGauge — Horizontal/Vertical Bar Meter

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT, RoundedCorners};
use crate::core::widget::{LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast};
use crate::utils::id::WidgetInternalId;
use std::sync::Arc;

// Reuse shared types from radial gauge (INV-311-3)
pub use crate::widgets::gauge::{GaugeFillStyle, GaugeMode, GaugeTickMarks, GaugeZone};

pub enum LinearGaugeOrientation {
    Horizontal,
    Vertical,
}

impl Default for LinearGaugeOrientation {
    fn default() -> Self {
        Self::Horizontal
    }
}

pub struct LinearGaugeConfig {
    pub min: f64,
    pub max: f64,
    /// Fill origin. Default: min (fill from left edge).
    pub origin: f64,
    pub orientation: LinearGaugeOrientation,
    /// Maximum 4 zones. Reuses GaugeZone.
    pub zones: Vec<GaugeZone>,
    pub mode: GaugeMode,
    pub fill_style: GaugeFillStyle,
    pub show_value: bool,
    pub formatter: Option<Arc<dyn Fn(f64) -> String>>,
    pub label: Option<String>,
    /// Bar thickness in logical pixels. Default: 16.0.
    pub bar_height: f32,
    pub track_color: Option<Color>,
    pub fill_color: Option<Color>,
    /// Corner radius. Default: 2.0. Set 0 for square.
    pub corner_radius: f32,
    /// Tick marks along the bar. Default: none (0 divisions).
    pub tick_marks: GaugeTickMarks,
    /// Show triangle pointer above bar at value position.
    pub show_pointer: bool,
    /// If true, widget signals needs_animation() to drive continuous frames.
    /// Use for live/real-time data displays. Default: false.
    pub live: bool,
}

impl Default for LinearGaugeConfig {
    fn default() -> Self {
        Self {
            min: 0.0,
            max: 100.0,
            origin: 0.0,
            orientation: LinearGaugeOrientation::Horizontal,
            zones: Vec::new(),
            mode: GaugeMode::Fill,
            fill_style: GaugeFillStyle::Solid,
            show_value: true,
            formatter: None,
            label: None,
            bar_height: 26.0,
            track_color: None,
            fill_color: None,
            corner_radius: 0.0,
            tick_marks: GaugeTickMarks::default(),
            show_pointer: false,
            live: false,
        }
    }
}

pub struct LinearGauge {
    id: WidgetInternalId,
    config: LinearGaugeConfig,
    value: f64,
}

impl LinearGauge {
    pub fn new(config: LinearGaugeConfig) -> Self {
        let value = config.min;
        Self {
            id: WidgetInternalId::new(),
            config,
            value,
        }
    }

    pub fn with_value(mut self, value: f64) -> Self {
        self.value = value.clamp(self.config.min, self.config.max);
        self
    }

    pub fn set_value(&mut self, value: f64) {
        self.value = value.clamp(self.config.min, self.config.max);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_horizontal(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        cfg: &LinearGaugeConfig,
        range: f64,
        normalized: f32,
        origin_t: f32,
        radius: f32,
        track_color: Color,
        fill_color: Color,
    ) {
        let pointer_offset = if cfg.show_pointer { 9.0 } else { 0.0 };
        let bar_rect = RectF::new(rect.x, rect.y + pointer_offset, rect.width, cfg.bar_height);

        // 1. Track
        cx.scene.push_rounded_rect(
            bar_rect,
            track_color,
            RoundedCorners::uniform(radius),
            LAYER_CONTENT + 2,
            None,
        );

        // 2. Zone backgrounds
        for zone in &cfg.zones {
            let z_start = ((zone.start - cfg.min) / range) as f32;
            let z_end = ((zone.end - cfg.min) / range) as f32;
            let z_start = z_start.clamp(0.0, 1.0);
            let z_end = z_end.clamp(0.0, 1.0);
            let zx = bar_rect.x + z_start * bar_rect.width;
            let zw = (z_end - z_start) * bar_rect.width;
            if zw > 0.0 {
                let zone_color = match cfg.fill_style {
                    GaugeFillStyle::ZoneColored => zone.color.with_alpha(0.4),
                    _ => zone.color.with_alpha(0.25),
                };
                cx.scene.push_rounded_rect(
                    RectF::new(zx, bar_rect.y, zw, bar_rect.height),
                    zone_color,
                    RoundedCorners::uniform(radius),
                    LAYER_CONTENT + 2,
                    None,
                );
            }
        }

        // 3. Fill bar
        let fill_start = origin_t.min(normalized);
        let fill_end = origin_t.max(normalized);
        let fill_x = bar_rect.x + fill_start * bar_rect.width;
        let fill_w = (fill_end - fill_start) * bar_rect.width;
        if fill_w > 0.5 {
            cx.scene.push_rounded_rect(
                RectF::new(fill_x, bar_rect.y, fill_w, bar_rect.height),
                fill_color,
                RoundedCorners::uniform(radius),
                LAYER_CONTENT + 3,
                None,
            );
        }

        // 4. Needle
        if cfg.mode == GaugeMode::Needle {
            let nx = bar_rect.x + normalized * bar_rect.width;
            let needle_color = cfg.fill_color.unwrap_or(cx.theme.colors.gauge.needle);
            cx.scene.push_rect(
                RectF::new(nx - 1.0, bar_rect.y, 2.0, bar_rect.height),
                needle_color,
                LAYER_CONTENT + 3,
                None,
            );
        }

        // 5. Tick marks
        if cfg.tick_marks.major_divisions > 0 {
            let total_ticks = cfg.tick_marks.major_divisions;
            let font_size = 10.0;
            for i in 0..=total_ticks {
                let t = i as f32 / total_ticks as f32;
                let tx = bar_rect.x + t * bar_rect.width;
                let tick_len = (cfg.tick_marks.major_length * bar_rect.height).max(6.0);
                let tick_y = bar_rect.y + bar_rect.height;
                cx.scene.push_rect(
                    RectF::new(tx - 0.5, tick_y, 1.0, tick_len),
                    cx.theme.colors.gauge.tick,
                    LAYER_CONTENT + 4,
                    None,
                );
                if cfg.tick_marks.show_labels {
                    let value = cfg.min + (i as f64 / total_ticks as f64) * (cfg.max - cfg.min);
                    let label_text = if (cfg.max - cfg.min).abs() >= 10.0 {
                        format!("{:.0}", value)
                    } else {
                        format!("{:.1}", value)
                    };
                    let run = cx.text_engine.shape(&label_text, font_size);
                    let lx = tx - run.width * 0.5;
                    let ly = tick_y + tick_len + 2.0;
                    cx.text_engine
                        .draw(&run, lx, ly, cx.theme.colors.gauge.tick_label, cx.scene);
                }
                if i < total_ticks && cfg.tick_marks.minor_per_major > 0 {
                    let minor_count = cfg.tick_marks.minor_per_major;
                    let minor_len = (cfg.tick_marks.minor_length * bar_rect.height).max(3.0);
                    for m in 1..=minor_count {
                        let mt = t + (m as f32 / ((minor_count + 1) as f32 * total_ticks as f32));
                        if mt > 1.0 {
                            break;
                        }
                        let mx = bar_rect.x + mt * bar_rect.width;
                        cx.scene.push_rect(
                            RectF::new(mx - 0.5, tick_y, 1.0, minor_len),
                            cx.theme.colors.gauge.tick,
                            LAYER_CONTENT + 4,
                            None,
                        );
                    }
                }
            }
        }

        // 6. Pointer (triangle above bar)
        if cfg.show_pointer {
            let nx = bar_rect.x + normalized * bar_rect.width;
            let pointer_color = cfg.fill_color.unwrap_or(cx.theme.colors.gauge.fill);
            let ptr_h = 8.0;
            let ptr_w = 6.0;
            let tip_y = bar_rect.y - 1.0;
            let base_y = tip_y - ptr_h;
            let mut path = crate::renderer::path::Path::new();
            path.move_to(nx, tip_y);
            path.line_to(nx - ptr_w * 0.5, base_y);
            path.line_to(nx + ptr_w * 0.5, base_y);
            path.commands
                .push(crate::renderer::path::PathCommand::Close);
            cx.scene
                .push_path(path, pointer_color, LAYER_CONTENT + 5, None);
        }

        // 7-8. Value + label text
        let mut below_bar_y = bar_rect.y + bar_rect.height;
        if cfg.tick_marks.major_divisions > 0 {
            let tick_len = (cfg.tick_marks.major_length * bar_rect.height).max(6.0);
            below_bar_y += tick_len;
            if cfg.tick_marks.show_labels {
                let tick_label_metrics = cx.text_engine.font_metrics(10.0);
                let tick_label_h = tick_label_metrics.ascent + tick_label_metrics.descent.abs();
                below_bar_y += tick_label_h + 2.0;
            }
        }
        if cfg.show_value {
            let text = match &cfg.formatter {
                Some(fmt) => fmt(self.value),
                None => format!("{:.0}", self.value),
            };
            let font_size = cx.theme.typography.font_size;
            let run = cx.text_engine.shape(&text, font_size);
            let text_x = bar_rect.x + (bar_rect.width - run.width) * 0.5;
            let text_y = below_bar_y + 4.0;
            cx.text_engine.draw(
                &run,
                text_x,
                text_y,
                cx.theme.colors.typography.primary,
                cx.scene,
            );
        }
        if let Some(label) = &cfg.label {
            let font_size = cx.theme.typography.font_size;
            let run = cx.text_engine.shape(label, font_size);
            let text_x = bar_rect.x + (bar_rect.width - run.width) * 0.5;
            let metrics = cx.text_engine.font_metrics(font_size);
            let line_h = metrics.ascent + metrics.descent.abs();
            let offset = if cfg.show_value { line_h + 4.0 } else { 0.0 };
            let text_y = below_bar_y + 4.0 + offset;
            cx.text_engine.draw(
                &run,
                text_x,
                text_y,
                cx.theme.colors.typography.muted,
                cx.scene,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_vertical(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        cfg: &LinearGaugeConfig,
        range: f64,
        normalized: f32,
        origin_t: f32,
        radius: f32,
        track_color: Color,
        fill_color: Color,
    ) {
        let bar_w = cfg.bar_height; // bar_height used as bar width in vertical
        let pointer_offset = if cfg.show_pointer { 9.0 } else { 0.0 };
        let bar_rect = RectF::new(rect.x + pointer_offset, rect.y, bar_w, rect.height);

        // 1. Track
        cx.scene.push_rounded_rect(
            bar_rect,
            track_color,
            RoundedCorners::uniform(radius),
            LAYER_CONTENT + 2,
            None,
        );

        // 2. Zone backgrounds (bottom-to-top)
        for zone in &cfg.zones {
            let z_start = ((zone.start - cfg.min) / range) as f32;
            let z_end = ((zone.end - cfg.min) / range) as f32;
            let z_start = z_start.clamp(0.0, 1.0);
            let z_end = z_end.clamp(0.0, 1.0);
            let zy = bar_rect.y + bar_rect.height - z_end * bar_rect.height;
            let zh = (z_end - z_start) * bar_rect.height;
            if zh > 0.0 {
                let zone_color = match cfg.fill_style {
                    GaugeFillStyle::ZoneColored => zone.color.with_alpha(0.4),
                    _ => zone.color.with_alpha(0.25),
                };
                cx.scene.push_rounded_rect(
                    RectF::new(bar_rect.x, zy, bar_w, zh),
                    zone_color,
                    RoundedCorners::uniform(radius),
                    LAYER_CONTENT + 2,
                    None,
                );
            }
        }

        // 3. Fill bar (bottom-to-top)
        let fill_start = origin_t.min(normalized);
        let fill_end = origin_t.max(normalized);
        let fill_h = (fill_end - fill_start) * bar_rect.height;
        let fill_y = bar_rect.y + bar_rect.height - fill_end * bar_rect.height;
        if fill_h > 0.5 {
            cx.scene.push_rounded_rect(
                RectF::new(bar_rect.x, fill_y, bar_w, fill_h),
                fill_color,
                RoundedCorners::uniform(radius),
                LAYER_CONTENT + 3,
                None,
            );
        }

        // 4. Needle (horizontal line at value)
        if cfg.mode == GaugeMode::Needle {
            let ny = bar_rect.y + bar_rect.height - normalized * bar_rect.height;
            let needle_color = cfg.fill_color.unwrap_or(cx.theme.colors.gauge.needle);
            cx.scene.push_rect(
                RectF::new(bar_rect.x, ny - 1.0, bar_w, 2.0),
                needle_color,
                LAYER_CONTENT + 3,
                None,
            );
        }

        // 5. Tick marks (to the right of bar)
        if cfg.tick_marks.major_divisions > 0 {
            let total_ticks = cfg.tick_marks.major_divisions;
            let font_size = 10.0;
            let tick_x = bar_rect.x + bar_w;
            for i in 0..=total_ticks {
                let t = i as f32 / total_ticks as f32;
                let ty = bar_rect.y + bar_rect.height - t * bar_rect.height;
                let tick_len = (cfg.tick_marks.major_length * bar_w).max(6.0);
                cx.scene.push_rect(
                    RectF::new(tick_x, ty - 0.5, tick_len, 1.0),
                    cx.theme.colors.gauge.tick,
                    LAYER_CONTENT + 4,
                    None,
                );
                if cfg.tick_marks.show_labels {
                    let value = cfg.min + (i as f64 / total_ticks as f64) * (cfg.max - cfg.min);
                    let label_text = if (cfg.max - cfg.min).abs() >= 10.0 {
                        format!("{:.0}", value)
                    } else {
                        format!("{:.1}", value)
                    };
                    let run = cx.text_engine.shape(&label_text, font_size);
                    let lx = tick_x + tick_len + 2.0;
                    let ly = ty - run.height * 0.5;
                    cx.text_engine
                        .draw(&run, lx, ly, cx.theme.colors.gauge.tick_label, cx.scene);
                }
                if i < total_ticks && cfg.tick_marks.minor_per_major > 0 {
                    let minor_count = cfg.tick_marks.minor_per_major;
                    let minor_len = (cfg.tick_marks.minor_length * bar_w).max(3.0);
                    for m in 1..=minor_count {
                        let mt = t + (m as f32 / ((minor_count + 1) as f32 * total_ticks as f32));
                        if mt > 1.0 {
                            break;
                        }
                        let my = bar_rect.y + bar_rect.height - mt * bar_rect.height;
                        cx.scene.push_rect(
                            RectF::new(tick_x, my - 0.5, minor_len, 1.0),
                            cx.theme.colors.gauge.tick,
                            LAYER_CONTENT + 4,
                            None,
                        );
                    }
                }
            }
        }

        // 6. Pointer (triangle to the left of bar)
        if cfg.show_pointer {
            let ny = bar_rect.y + bar_rect.height - normalized * bar_rect.height;
            let pointer_color = cfg.fill_color.unwrap_or(cx.theme.colors.gauge.fill);
            let ptr_w = 8.0;
            let ptr_h = 6.0;
            let tip_x = bar_rect.x - 1.0;
            let base_x = tip_x - ptr_w;
            let mut path = crate::renderer::path::Path::new();
            path.move_to(tip_x, ny);
            path.line_to(base_x, ny - ptr_h * 0.5);
            path.line_to(base_x, ny + ptr_h * 0.5);
            path.commands
                .push(crate::renderer::path::PathCommand::Close);
            cx.scene
                .push_path(path, pointer_color, LAYER_CONTENT + 5, None);
        }
    }
}

impl WidgetDowncast for LinearGauge {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for LinearGauge {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[crate::core::widget_tree::NodeId],
    ) -> LayoutResult {
        let cfg = &self.config;

        match cfg.orientation {
            LinearGaugeOrientation::Horizontal => {
                let bar_h = cfg.bar_height;
                let mut total_h = bar_h;

                if cfg.show_pointer {
                    total_h += 9.0;
                }

                if cfg.tick_marks.major_divisions > 0 {
                    let tick_len = (cfg.tick_marks.major_length * cfg.bar_height).max(6.0);
                    total_h += tick_len;
                    if cfg.tick_marks.show_labels {
                        let label_metrics = cx.text_engine.font_metrics(10.0);
                        let label_h = label_metrics.ascent + label_metrics.descent.abs();
                        total_h += label_h + 2.0;
                    }
                }

                if cfg.show_value || cfg.label.is_some() {
                    let font_size = cx.theme.typography.font_size;
                    let metrics = cx.text_engine.font_metrics(font_size);
                    let line_h = metrics.ascent + metrics.descent.abs();
                    if cfg.show_value {
                        total_h += line_h + 4.0;
                    }
                    if cfg.label.is_some() {
                        total_h += line_h + 2.0;
                    }
                }

                let width = if constraints.max_width.is_finite() {
                    constraints.max_width
                } else {
                    200.0
                };

                LayoutResult::fit(Size::new(width, total_h))
            }
            LinearGaugeOrientation::Vertical => {
                let bar_w = cfg.bar_height; // bar_height used as bar width in vertical
                let mut total_w = bar_w;

                // Space for ticks + labels to the right of bar
                if cfg.tick_marks.major_divisions > 0 {
                    let tick_len = (cfg.tick_marks.major_length * bar_w).max(6.0);
                    total_w += tick_len;
                    if cfg.tick_marks.show_labels {
                        total_w += 30.0;
                    }
                }

                // Space for pointer to the left of bar
                if cfg.show_pointer {
                    total_w += 9.0;
                }

                let height = if constraints.max_height.is_finite() {
                    constraints.max_height
                } else {
                    200.0
                };

                LayoutResult::fit(Size::new(total_w, height))
            }
        }
    }

    fn paint(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        _children: &[crate::core::widget_tree::NodeId],
    ) {
        let cfg = &self.config;
        let range = cfg.max - cfg.min;
        if range <= 0.0 {
            return;
        }

        let normalized = ((self.value - cfg.min) / range) as f32;
        let origin_t = ((cfg.origin.max(cfg.min) - cfg.min) / range) as f32;
        let normalized = normalized.clamp(0.0, 1.0);
        let origin_t = origin_t.clamp(0.0, 1.0);
        let radius = cfg.corner_radius;
        let track_color = cfg.track_color.unwrap_or(cx.theme.colors.gauge.track);

        let fill_color = match cfg.fill_style {
            GaugeFillStyle::ZoneColored => {
                let val_t = normalized as f64;
                cfg.zones
                    .iter()
                    .find(|z| {
                        let zs = (z.start - cfg.min) / range;
                        let ze = (z.end - cfg.min) / range;
                        val_t >= zs && val_t <= ze
                    })
                    .map(|z| z.color)
                    .unwrap_or(cfg.fill_color.unwrap_or(cx.theme.colors.gauge.fill))
            }
            _ => cfg.fill_color.unwrap_or(cx.theme.colors.gauge.fill),
        };

        match cfg.orientation {
            LinearGaugeOrientation::Horizontal => {
                self.paint_horizontal(
                    cx,
                    rect,
                    cfg,
                    range,
                    normalized,
                    origin_t,
                    radius,
                    track_color,
                    fill_color,
                );
            }
            LinearGaugeOrientation::Vertical => {
                self.paint_vertical(
                    cx,
                    rect,
                    cfg,
                    range,
                    normalized,
                    origin_t,
                    radius,
                    track_color,
                    fill_color,
                );
            }
        }
    }

    fn update(&mut self, _dt: f32, _cx: &mut UpdateContext) {}

    fn needs_animation(&self) -> bool {
        self.config.live
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "LinearGauge"
    }
}
