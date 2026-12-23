//! SPEC-HAL-272 HSV instrument with a saturation/value square and hue strip.
//!
//! [`ColorPicker`] stores the current preview as hue-turn fraction, saturation
//! and value. Pointer interaction changes that preview; the instrument has no
//! commit callback or separate committed-value latch. [`ColorPickerField`](crate::widgets::color_picker_field::ColorPickerField)
//! supplies the existing anchored popup, explicit OK and rollback policy.

use crate::{
    core::{
        event::{Event, EventPhase, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::{Color, ColorStop, LAYER_CONTENT, RoundedCorners},
        scene::linear_to_srgb,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

// HSV conversion uses sRGB components and a normalized turn fraction for hue.

/// Convert turn-fraction HSV to sRGB components without additional input validation.
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let c = v * s;
    let hp = h * 6.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let m = v - c;

    let (r, g, b) = if hp < 1.0 {
        (c, x, 0.0)
    } else if hp < 2.0 {
        (x, c, 0.0)
    } else if hp < 3.0 {
        (0.0, c, x)
    } else if hp < 4.0 {
        (0.0, x, c)
    } else if hp < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    (r + m, g + m, b + m)
}

/// Convert sRGB components to HSV; a near-zero chroma delta selects hue zero.
fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;

    let v = max;
    let s = if max > 0.0 { delta / max } else { 0.0 };

    let h = if delta < f32::EPSILON {
        0.0
    } else if (max - r).abs() < f32::EPSILON {
        ((g - b) / delta).rem_euclid(6.0) / 6.0
    } else if (max - g).abs() < f32::EPSILON {
        ((b - r) / delta + 2.0) / 6.0
    } else {
        ((r - g) / delta + 4.0) / 6.0
    };

    (h, s, v)
}

// The active drag belongs to this instrument's ordinary routed pointer input.

/// The instrument region currently receiving a routed pointer drag.
#[derive(Copy, Clone, Debug, PartialEq)]
enum DragTarget {
    SvArea,
    HueStrip,
}

/// An interactive HSV preview instrument with a saturation/value square and hue strip.
///
/// Starts at red: hue `0`, saturation `1`, value `1`. Hue is stored as a fraction
/// of one turn, not degrees. Reads convert the preview to an opaque [`Color`]
/// with linear-stored RGB; programmatic writes convert linear RGB back through
/// sRGB and ignore alpha. No separate selected value or commit notification is
/// maintained here.
///
/// Ordinary pointer input updates the preview and ends dragging on primary release.
/// [`Self::with_embedded`] selects the existing popup paint profile; it does not
/// mount an overlay or grant a new input owner.
pub struct ColorPicker {
    /// Stable identity of this standalone instrument.
    id: WidgetInternalId,

    /// Stored hue as a turn fraction; pointer interaction clamps it to `0..=1`.
    hue: f32,

    /// Current saturation component, updated directly during an SV drag.
    saturation: f32,

    /// Current value component, increasing toward the top of the SV square.
    value: f32,

    /// Current SV or hue drag, retained through ordinary pointer capture.
    drag_target: Option<DragTarget>,

    /// Reported layout size used by the existing local pointer-region mapping.
    layout_size: Size,

    /// Use popup content layers and the owning shell's clip instead of an inline clip.
    embedded: bool,
}

impl ColorPicker {
    /// Construct a red preview with no active drag and the ordinary inline paint profile.
    ///
    /// The cached input size starts at zero and is populated by Layout. Construction
    /// does not capture a pointer, commit a color or register an overlay.
    pub fn new() -> Self {
        Self {
            id:          WidgetInternalId::new(),
            hue:         0.0,
            saturation:  1.0,
            value:       1.0,
            drag_target: None,
            layout_size: Size::zero(),
            embedded:    false,
        }
    }

    /// Convert the current HSV preview to an opaque [`Color`] with linear-stored RGB.
    ///
    /// HSV conversion produces sRGB components passed to [`Color::from_srgb`]; alpha
    /// is always `1`. This is a preview read, not a committed-value acknowledgment.
    pub fn color(&self) -> Color {
        let (r, g, b) = hsv_to_rgb(self.hue, self.saturation, self.value);
        Color::from_srgb(r, g, b, 1.0)
    }

    /// Replace the preview from the supplied color's linear RGB, ignoring alpha.
    ///
    /// Converts RGB through sRGB into stored HSV without an independent validation or
    /// clamping pass. Preserves any active drag and does not commit or notify. A
    /// mounted caller reports the retained paint effect through its ordinary checked
    /// widget-update owner.
    pub fn set_color(&mut self, color: Color) {
        // Color stores linear RGB internally; convert back to sRGB for HSV conversion.
        let r = linear_to_srgb(color.r);
        let g = linear_to_srgb(color.g);
        let b = linear_to_srgb(color.b);
        let (h, s, v) = rgb_to_hsv(r, g, b);

        self.hue = h;
        self.saturation = s;
        self.value = v;
    }

    /// Clear the active drag without changing HSV or producing a commit.
    pub(crate) fn end_drag(&mut self) {
        self.drag_target = None;
    }

    /// Return the stored `(hue, saturation, value)` preview components.
    ///
    /// Hue uses a turn fraction, including the pointer path's `1` endpoint. This
    /// getter performs no degree conversion or additional normalization.
    pub fn hsv(&self) -> (f32, f32, f32) {
        (self.hue, self.saturation, self.value)
    }

    /// Choose inline content layers or the existing popup foreground layer.
    fn base_layer(&self) -> u32 {
        if self.embedded { crate::core::paint::LAYER_OVERLAY + 5 } else { LAYER_CONTENT }
    }

    /// Select the existing embedded paint profile, leaving color and input behavior intact.
    ///
    /// When true, content begins at `LAYER_OVERLAY + 5` and the inline allocation clip
    /// is skipped so the owning popup shell can clip it. This creates no overlay,
    /// registration, background container or independent input authority.
    pub fn with_embedded(mut self, embedded: bool) -> Self {
        self.embedded = embedded;
        self
    }

    /// Format the current preview as uppercase six-digit `#RRGGBB`, without alpha.
    ///
    /// Converts HSV to sRGB components, rounds each component times `255` and casts it
    /// to a byte before formatting. This neither parses text nor commits the preview.
    pub fn hex_string(&self) -> String {
        let (r, g, b) = hsv_to_rgb(self.hue, self.saturation, self.value);
        let ri = (r * 255.0).round() as u8;
        let gi = (g * 255.0).round() as u8;
        let bi = (b * 255.0).round() as u8;
        format!("#{:02X}{:02X}{:02X}", ri, gi, bi)
    }
}

impl Default for ColorPicker {
    /// Construct the same red, non-dragging inline preview as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for ColorPicker {
    /// Expose this concrete instrument for ordinary immutable widget downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Expose this concrete instrument for ordinary checked mutable downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ColorPicker {
    /// Measure the theme's SV square, gap and hue strip, capped by maximum constraints.
    ///
    /// Caches the reported size for local pointer mapping. Painting retains the
    /// existing theme-sized instrument rectangles.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let geom = &cx.theme.geometry.color_picker;
        let width = geom.sv_size;
        let height = geom.sv_size + geom.strip_gap + geom.hue_strip_height;

        let w = width.min(constraints.max_width);
        let h = height.min(constraints.max_height);
        self.layout_size = Size::new(w, h);

        LayoutResult::fit(self.layout_size)
    }

    /// Paint the SV draw, hue gradient and selection markers using current theme metrics.
    ///
    /// Each SV request carries its own rectangle, hue and radius through the existing
    /// paint owner. The inline profile clips to its allocation; the embedded profile
    /// uses its owning shell's clip and popup content layers.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let geom = &cx.theme.geometry.color_picker;
        let radius = geom.radius;
        let border_color = cx.theme.color_picker_instrument_edge();
        let pixel = cx.one_px();
        let (marker_light, marker_dark) = cx.theme.color_picker_marker_colors();
        let base = self.base_layer();

        // An inline picker owns only its allocation. The embedded owner already
        // clips to the popup face, including its existing marker clearance.
        if !self.embedded {
            cx.scene.begin_clip(rect, None);
        }

        // SV area rect
        let sv_rect = RectF::new(rect.x, rect.y, geom.sv_size, geom.sv_size);

        // Hue strip rect
        let strip_y = rect.y + geom.sv_size + geom.strip_gap;
        let strip_rect = RectF::new(rect.x, strip_y, geom.sv_size, geom.hue_strip_height);

        // --- SV Area (custom shader) ---
        cx.paint_color_picker_sv(sv_rect, self.hue, radius, base);

        cx.scene
            .push_border_rounded_rect(sv_rect, border_color, pixel, RoundedCorners::uniform(radius), base + 1, None);

        // SV indicator dot
        let dot_x = sv_rect.x + self.saturation * sv_rect.width;
        let dot_y = sv_rect.y + (1.0 - self.value) * sv_rect.height;
        let dot_r = 5.0;
        let dot_rect = RectF::new(dot_x - dot_r, dot_y - dot_r, dot_r * 2.0, dot_r * 2.0);

        // Two real circular strokes leave the selected SV color visible.
        cx.scene
            .push_border_rounded_rect(dot_rect, marker_dark, pixel, RoundedCorners::uniform(dot_r), base + 2, None);
        cx.scene.push_border_rounded_rect(
            dot_rect.expand(-pixel),
            marker_light,
            2.0 * pixel,
            RoundedCorners::uniform((dot_r - pixel).max(0.0)),
            base + 3,
            None,
        );

        // --- Hue Strip (gradient pipeline) ---
        let hue_stops = [
            ColorStop {
                offset: 0.000,
                color:  Color::from_srgb(1.0, 0.0, 0.0, 1.0),
            },
            ColorStop {
                offset: 0.167,
                color:  Color::from_srgb(1.0, 1.0, 0.0, 1.0),
            },
            ColorStop {
                offset: 0.333,
                color:  Color::from_srgb(0.0, 1.0, 0.0, 1.0),
            },
            ColorStop {
                offset: 0.500,
                color:  Color::from_srgb(0.0, 1.0, 1.0, 1.0),
            },
            ColorStop {
                offset: 0.667,
                color:  Color::from_srgb(0.0, 0.0, 1.0, 1.0),
            },
            ColorStop {
                offset: 0.833,
                color:  Color::from_srgb(1.0, 0.0, 1.0, 1.0),
            },
            ColorStop {
                offset: 1.000,
                color:  Color::from_srgb(1.0, 0.0, 0.0, 1.0),
            },
        ];

        cx.paint_linear_gradient(strip_rect, radius, (0.0, 0.5), (1.0, 0.5), &hue_stops, base);

        cx.scene
            .push_border_rounded_rect(strip_rect, border_color, pixel, RoundedCorners::uniform(radius), base + 1, None);

        // Hue indicator line
        let hue_x = strip_rect.x + self.hue * strip_rect.width;
        let indicator_w = 3.0;
        let indicator_rect = RectF::new(hue_x - indicator_w * 0.5, strip_rect.y, indicator_w, strip_rect.height);
        let indicator_radius = (indicator_w * 0.5).min(strip_rect.height * 0.5);

        cx.scene
            .push_rounded_rect(indicator_rect, marker_light, RoundedCorners::uniform(indicator_radius), base + 2, None);
        cx.scene
            .push_border_rounded_rect(indicator_rect, marker_dark, pixel, RoundedCorners::uniform(indicator_radius), base + 3, None);

        if !self.embedded {
            cx.scene.end_clip();
        }
    }

    /// Return the stable identity of this instrument.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Keep the instrument eligible for the ordinary hit-test path.
    fn hit_testable(&self) -> bool {
        true
    }

    /// Handle Target-phase primary presses, active drags and primary releases.
    ///
    /// Uses the cached layout size for the existing SV/hue region mapping, clamps
    /// pointer-derived components and requests pointer capture on a press. Release
    /// ends a drag without committing; this instrument has no commit callback.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Only ordinary Target delivery may update this instrument's preview.
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                let (local_x, local_y) = pe.local_pos;

                match pe.kind {
                    PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        // Determine which region was hit (SV area is a square with side = width)
                        if local_y >= 0.0 && local_y < self.layout_size.width && local_x >= 0.0 && local_x <= self.layout_size.width {
                            // SV area
                            self.drag_target = Some(DragTarget::SvArea);
                            self.saturation = (local_x / self.layout_size.width).clamp(0.0, 1.0);
                            self.value = (1.0 - local_y / self.layout_size.width).clamp(0.0, 1.0);
                            cx.capture_pointer(PointerButton::Primary);
                            true
                        } else if local_y > self.layout_size.width && local_y <= self.layout_size.height {
                            // Hue strip
                            self.drag_target = Some(DragTarget::HueStrip);
                            self.hue = (local_x / self.layout_size.width).clamp(0.0, 1.0);
                            cx.capture_pointer(PointerButton::Primary);
                            true
                        } else {
                            false
                        }
                    }
                    PointerEventKind::Move => {
                        if let Some(target) = self.drag_target {
                            match target {
                                DragTarget::SvArea => {
                                    self.saturation = (local_x / self.layout_size.width).clamp(0.0, 1.0);
                                    self.value = (1.0 - local_y / self.layout_size.width).clamp(0.0, 1.0);
                                }
                                DragTarget::HueStrip => {
                                    self.hue = (local_x / self.layout_size.width).clamp(0.0, 1.0);
                                }
                            }
                            true
                        } else {
                            false
                        }
                    }
                    PointerEventKind::Up => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        if self.drag_target.is_some() {
                            self.end_drag();
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// Name the instrument in existing widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "ColorPicker"
    }
}
