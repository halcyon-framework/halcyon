//! Structural bands, verbatim metadata and externally controlled disclosure.
//!
//! Binding SPEC-HAL-351 separates [`SectionBandHeader`], [`SectionMetaHeader`] and
//! [`DisclosureSectionHeader`]. They measure and paint their own header surfaces,
//! not the content below them. The descriptive `SectionHeader` remains a separate
//! surface under SPEC-HAL-214/349.
//!
//! Labels are stored verbatim and displayed with ASCII uppercasing; metadata is
//! caller-provided text displayed unchanged. Layout refreshes compact typography
//! from the active theme, while the existing logical extents and insets remain
//! fixed. Markers select edge paint, independently of actual focus or selection.
//!
//! Disclosure requests use an explicit callback. Expanded state, content visibility
//! and any disclosure-aware viewport coordination remain with the controller or
//! application; these headers infer no anchoring transaction. Raw configuration
//! methods do not notify a widget tree. Callers own the ordinary invalidation
//! needed when mutating a retained header.

use std::cell::Cell;

use crate::{
    core::{
        animation::{Animation, Easing, TransitionHandle},
        event::{Event, EventPhase, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        paint::{Color, LAYER_CONTENT, RoundedCorners},
        text_engine::UiText,
        text_shaper::ClusterGap,
        theme::Theme,
        widget::{EventContext, FocusIndicatorGeometry, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    platform::font_manager::DesktopFont,
    utils::id::WidgetInternalId,
    widgets::disclosure_indicator::paint_disclosure_indicator,
};

// Existing logical recipe used by this file's layout and paint paths.
// These values describe installed geometry, not an additional theme requirement.

// Natural passive-band height before parent constraints.
const BAND_HEIGHT: f32 = 24.0;

// Natural interactive-header height before parent constraints.
const DISCLOSURE_HEIGHT: f32 = 24.0;

// Horizontal inset used by band text and the disclosure-control slot.
const H_PADDING: f32 = 8.0;

// Text-run origin inset below the top edge, not a measured baseline offset.
const TEXT_TOP: f32 = 5.0;

// Additional natural-width reserve for a present metadata string.
const META_GAP: f32 = 8.0;

// Width reserved for the disclosure control before the header label.
const DISCLOSURE_CONTROL_WIDTH: f32 = 20.0;

// Nominal compact-control edge, subsequently limited by its slot extents.
const DISCLOSURE_BUTTON_SIZE: f32 = 16.0;

// Nominal box for the passive indicator within the compact control.
const DISCLOSURE_ICON_BOX_SIZE: f32 = 12.0;

// Gap from the reserved control slot to the label allocation.
const DISCLOSURE_CONTROL_GAP: f32 = 4.0;

// Radius shared by the compact control and its normal focus geometry.
const DISCLOSURE_CONTROL_RADIUS: f32 = 3.0;

// Structural-line thickness and minimum logical edge-marker width.
const HAIRLINE: f32 = 1.0;

/// Theme-background level for the two passive band headers.
///
/// This selects paint only; it does not derive or change application hierarchy.
/// The default is [`Self::Section`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionBandLevel {
    /// Default level using the theme's list header background.
    #[default]
    Section,

    /// Secondary level using the theme's list subheader background.
    SubSection,
}

/// Caller-supplied edge-paint treatment, separate from actual focus and selection.
///
/// Choosing a marker neither focuses nor selects a node and is not automatically
/// synchronized with those domains. The default is [`Self::None`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionBandMarker {
    /// Default: omit the edge marker.
    #[default]
    None,

    /// Paint an edge marker with the theme's focus-border color, without focusing.
    Focus,

    /// Paint an edge marker with the theme's primary accent, without selecting.
    Selection,
}

/// Local disclosure visuals, independent of externally supplied expansion state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DisclosureHeaderState {
    /// Resting phase, also used after a pressed pointer leaves the header.
    Idle,

    /// Hover phase, including the visual state after a primary Up inside.
    Hovered,

    /// Pointer-press or armed keyboard-pulse visual phase.
    Pressed,
}

/// Compact font sizes settled during Layout and reused by Paint.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SectionSurfaceTypography {
    /// Binding and size for the ASCII-uppercased header label.
    label: UiText,

    /// Binding and size for caller-supplied metadata, shaped verbatim.
    meta: UiText,
}

impl SectionSurfaceTypography {
    fn for_theme(theme: &Theme) -> Self {
        let size = (theme.typography.font_size - 2.0).max(10.0).round();
        let mut label = theme.ui_text(size, DesktopFont::SemiBold);
        if label.font.is_some()
            && let Ok(gap) = ClusterGap::new(size * 0.06)
        {
            label = label.with_gap(gap);
        }
        Self {
            label,
            meta: theme.ui_body(size),
        }
    }
}

impl Default for SectionSurfaceTypography {
    fn default() -> Self {
        // Constructors use a base of thirteen until Layout reads the active theme.
        let unbound = UiText::new(11.0, None);
        Self {
            label: unbound,
            meta:  unbound,
        }
    }
}

/// Passive tonal band labeling a structural group without owning its content.
///
/// The label is stored verbatim and shaped with ASCII uppercasing for Layout and
/// Paint. Compact typography is refreshed from the theme during Layout. Natural
/// height is 24 logical units; parent constraints determine the actual allocation.
/// No wrapping, ellipsis or full-fit guarantee is added at narrow widths.
///
/// The default background level is [`SectionBandLevel::Section`] and marker is
/// [`SectionBandMarker::None`]. This header is not hit-testable and measures only
/// itself; it does not arrange content below it or own expansion or domain state.
pub struct SectionBandHeader {
    /// Opaque identity of this header instance.
    id: WidgetInternalId,

    /// Verbatim label; display uppercasing does not mutate this storage.
    label: String,

    /// Stored background choice, independent of application hierarchy.
    level: SectionBandLevel,

    /// Stored edge-paint treatment, independent of actual focus/selection.
    marker: SectionBandMarker,

    /// Most recently settled compact sizes, or the construction fallback.
    typography: SectionSurfaceTypography,
}

impl SectionBandHeader {
    /// Stores the label with a fresh identity, Section level and no edge marker.
    ///
    /// Text is retained verbatim; only display shaping uppercases ASCII. Initial
    /// typography uses a base of 13 (sizes 11), replaced from the theme in Layout.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id:         WidgetInternalId::new(),
            label:      label.into(),
            level:      SectionBandLevel::Section,
            marker:     SectionBandMarker::None,
            typography: SectionSurfaceTypography::default(),
        }
    }

    /// Selects the theme-background level without assigning hierarchy semantics.
    ///
    /// This stores the flag only; it performs no callback or tree invalidation.
    pub fn with_level(mut self, level: SectionBandLevel) -> Self {
        self.level = level;
        self
    }

    /// Selects the edge-paint treatment without focusing or selecting anything.
    ///
    /// This stores the marker only and sends no tree notification.
    pub fn with_marker(mut self, marker: SectionBandMarker) -> Self {
        self.marker = marker;
        self
    }

    /// Returns the stored background level used by this band's paint path.
    pub fn level(&self) -> SectionBandLevel {
        self.level
    }

    /// Returns the stored edge treatment, not the current focus/selection state.
    pub fn marker(&self) -> SectionBandMarker {
        self.marker
    }

    #[cfg(test)]
    pub(crate) fn test_label(&self) -> &str {
        &self.label
    }
}

/// Passive tonal band with caller-provided read-only metadata.
///
/// Metadata is stored and painted verbatim; the header computes no count, status
/// or policy result. Only the label is ASCII-uppercased for Layout and Paint.
/// Compact typography follows the theme in Layout, with Section level and no
/// marker by default, as for [`SectionBandHeader`].
///
/// Natural width reserves the label, metadata and their existing insets/gap.
/// Paint right-aligns metadata subject to the left inset; there is no label/meta
/// overlap prevention, ellipsis or full-fit guarantee under narrow constraints.
/// This non-hit-testable header neither edits metadata nor owns content below it.
pub struct SectionMetaHeader {
    /// Opaque identity of this header instance.
    id: WidgetInternalId,

    /// Verbatim label, uppercased only when shaping its displayed form.
    label: String,

    /// Caller-provided display text, never computed or reformatted by this header.
    meta: String,

    /// Stored choice of the theme's header or subheader background.
    level: SectionBandLevel,

    /// Stored edge treatment, independent of actual focus/selection.
    marker: SectionBandMarker,

    /// Most recently settled compact sizes, or the construction fallback.
    typography: SectionSurfaceTypography,
}

impl SectionMetaHeader {
    /// Stores the label and metadata verbatim with Section level and no marker.
    ///
    /// A fresh identity is generated. Initial compact sizes are 11 from the base-13
    /// construction fallback; Layout replaces them from the active theme.
    pub fn new(label: impl Into<String>, meta: impl Into<String>) -> Self {
        Self {
            id:         WidgetInternalId::new(),
            label:      label.into(),
            meta:       meta.into(),
            level:      SectionBandLevel::Section,
            marker:     SectionBandMarker::None,
            typography: SectionSurfaceTypography::default(),
        }
    }

    /// Selects this band's theme-background level without changing metadata.
    ///
    /// This raw flag assignment invokes no callback or tree invalidation.
    pub fn with_level(mut self, level: SectionBandLevel) -> Self {
        self.level = level;
        self
    }

    /// Stores an edge treatment without changing focus, selection or metadata.
    ///
    /// This builder sends no tree notification.
    pub fn with_marker(mut self, marker: SectionBandMarker) -> Self {
        self.marker = marker;
        self
    }

    /// Returns the stored background level used when painting the band.
    pub fn level(&self) -> SectionBandLevel {
        self.level
    }

    /// Returns the stored edge treatment, independently of actual focus/selection.
    pub fn marker(&self) -> SectionBandMarker {
        self.marker
    }

    /// Borrows the caller-provided metadata exactly as stored and displayed.
    ///
    /// Reading it performs no computation, formatting or tree notification.
    pub fn meta(&self) -> &str {
        &self.meta
    }
}

/// Focusable section row that requests changes to externally owned expansion.
///
/// The supplied `expanded` flag is a display projection, never flipped internally.
/// An installed callback receives a synchronous request, followed by Layout
/// invalidation; without a callback the request helper does neither. Content
/// visibility and any viewport-preservation transaction remain externally owned.
/// The label is stored verbatim and displayed with ASCII uppercasing.
///
/// Target primary Up inside the whole header requests a toggle without checking
/// a previous Pressed phase; this path makes no explicit capture-release call.
/// Keyboard activation arms a visual pulse. While armed, a Target key-up of
/// Enter, Space or lowercase 'i' consumes it and requests a toggle, without
/// retaining which original key armed it. Blur clears the arm and fades pressed
/// progress; mount resets local state, handles, samples and the arm.
///
/// Pointer ownership covers the header, while normal focus geometry targets the
/// compact inset control, not the passive indicator mark. [`SectionBandMarker`]
/// is a separate raw edge treatment. Theme typography is refreshed in Layout;
/// the existing fixed logical recipe and animation timings remain unchanged.
pub struct DisclosureSectionHeader {
    /// Opaque identity of this retained header instance.
    id: WidgetInternalId,

    /// Verbatim label, uppercased only for displayed shaping.
    label: String,

    /// External expansion projection; visual interaction never changes it.
    expanded: bool,

    /// Caller-supplied edge treatment, distinct from normal focus projection.
    marker: SectionBandMarker,

    /// Optional synchronous request; its presence also gates Layout invalidation.
    on_toggle: Option<Box<dyn FnMut()>>,

    /// Compact sizes refreshed from the current theme during Layout.
    typography: SectionSurfaceTypography,

    /// Local pointer/keyboard visual phase, not expansion or content visibility.
    state: DisclosureHeaderState,

    /// Allocated header bounds used by inclusive local pointer checks.
    layout_bounds: Size,

    /// Cached hover progress, sampled under the paint-mutation guard.
    hover_t: Cell<f32>,

    /// Existing hover handle, retired locally when its sample is unavailable.
    hover_anim: Cell<Option<TransitionHandle>>,

    /// Cached pressed progress, with event-time fallback and guarded paint sampling.
    pressed_t: Cell<f32>,

    /// Existing pressed handle, independent of the expansion projection.
    pressed_anim: Cell<Option<TransitionHandle>>,

    /// Armed visual pulse; stores no identity of the originating activation key.
    keyboard_pulse_active: Cell<bool>,
}

impl DisclosureSectionHeader {
    /// Stores the label and supplied expansion projection with no request callback.
    ///
    /// Starts with a fresh identity, no marker, idle visuals, zero bounds/progress,
    /// no handles and an unarmed keyboard pulse. Initial compact sizes are 11 from
    /// the base-13 fallback; Layout refreshes them from the theme. No content or
    /// controller is created or inspected.
    pub fn new(label: impl Into<String>, expanded: bool) -> Self {
        Self {
            id: WidgetInternalId::new(),
            label: label.into(),
            expanded,
            marker: SectionBandMarker::None,
            on_toggle: None,
            typography: SectionSurfaceTypography::default(),
            state: DisclosureHeaderState::Idle,
            layout_bounds: Size::zero(),
            hover_t: Cell::new(0.0),
            hover_anim: Cell::new(None),
            pressed_t: Cell::new(0.0),
            pressed_anim: Cell::new(None),
            keyboard_pulse_active: Cell::new(false),
        }
    }

    /// Installs the synchronous request callback without taking expansion ownership.
    ///
    /// A request invokes the callback and then invalidates Layout only when a
    /// callback is installed. It never flips the supplied expansion flag or
    /// directly changes content visibility or viewport anchoring.
    pub fn on_toggle<F: FnMut() + 'static>(mut self, f: F) -> Self {
        self.on_toggle = Some(Box::new(f));
        self
    }

    /// Stores a new display projection without invoking a callback or invalidation.
    ///
    /// This is a raw assignment. The caller owns controller consistency and the
    /// ordinary notification needed to redraw a retained header.
    pub fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
    }

    /// Returns the stored projection, not a value derived from content or visuals.
    pub fn expanded(&self) -> bool {
        self.expanded
    }

    /// Stores an edge treatment without focusing, selecting or notifying the tree.
    ///
    /// The marker is independent of normal compact-control focus geometry.
    pub fn with_marker(mut self, marker: SectionBandMarker) -> Self {
        self.marker = marker;
        self
    }

    /// Assigns the raw edge treatment without requesting Paint or Layout.
    ///
    /// It does not change focus or selection. The caller owns retained invalidation.
    pub fn set_marker(&mut self, marker: SectionBandMarker) {
        self.marker = marker;
    }

    /// Returns the stored edge treatment, independently of the actual focus owner.
    pub fn marker(&self) -> SectionBandMarker {
        self.marker
    }

    /// Delivers an installed request and invalidates Layout; absence does neither.
    fn request_toggle(&mut self, cx: &mut EventContext) {
        if let Some(callback) = &mut self.on_toggle {
            callback();
            cx.invalidate_layout();
        }
    }

    /// Tests inclusive local header bounds, without qualifying a prior press.
    fn pointer_inside(&self, local_pos: (f32, f32)) -> bool {
        let (local_x, local_y) = local_pos;
        local_x >= 0.0 && local_x <= self.layout_bounds.width && local_y >= 0.0 && local_y <= self.layout_bounds.height
    }

    /// Starts from cached hover progress, or stores the target if no handle is given.
    fn animate_hover_to(&self, cx: &mut EventContext, to: f32, duration: f32, easing: Easing) {
        let anim = Animation {
            from: self.hover_t.get(),
            to,
            duration,
            easing,
        };

        if let Some(handle) = cx.start_animation(anim) {
            self.hover_anim.set(Some(handle));
        } else {
            self.hover_t.set(to);
            self.hover_anim.set(None);
        }
    }

    /// Starts from cached pressed progress, with the same immediate local fallback.
    fn animate_pressed_to(&self, cx: &mut EventContext, to: f32, duration: f32, easing: Easing) {
        let anim = Animation {
            from: self.pressed_t.get(),
            to,
            duration,
            easing,
        };

        if let Some(handle) = cx.start_animation(anim) {
            self.pressed_anim.set(Some(handle));
        } else {
            self.pressed_t.set(to);
            self.pressed_anim.set(None);
        }
    }

    /// Samples existing visual handles without changing expansion or controller state.
    fn refresh_animation_cache(&self, cx: &mut PaintContext) {
        // HAL021: Only these hover/pressed cache samples mutate under the guard.
        // Each unavailable sample clears its own handle, retaining the last value.
        let _allow = crate::core::rect_authority::AllowPaintMutationGuard::enter();
        crate::core::rect_authority::assert_paint_mutation_authorized("DisclosureSectionHeader::paint: hover_t/pressed_t");

        if let Some(handle) = self.hover_anim.get() {
            if let Some(value) = cx.get_animation::<f32>(handle) {
                self.hover_t.set(value);
            } else {
                self.hover_anim.set(None);
            }
        }

        if let Some(handle) = self.pressed_anim.get() {
            if let Some(value) = cx.get_animation::<f32>(handle) {
                self.pressed_t.set(value);
            } else {
                self.pressed_anim.set(None);
            }
        }
    }
}

/// Resolves only the stored band's theme-background choice.
fn band_background(cx: &PaintContext, level: SectionBandLevel) -> Color {
    match level {
        SectionBandLevel::Section => cx.theme.colors.list.header_background,
        SectionBandLevel::SubSection => cx.theme.colors.list.subheader_background,
    }
}

/// Maps raw marker treatment to paint color without accessing focus/selection owners.
fn marker_color(cx: &PaintContext, marker: SectionBandMarker) -> Option<Color> {
    match marker {
        SectionBandMarker::None => None,
        SectionBandMarker::Focus => Some(cx.theme.colors.borders.focus),
        SectionBandMarker::Selection => Some(cx.theme.colors.accents.primary),
    }
}

/// Builds the ASCII-uppercased display string without mutating retained label storage.
fn label_text(label: &str) -> String {
    label.to_ascii_uppercase()
}

/// Applies the supplied axis limits with the existing clamp arithmetic.
fn constrained_size(constraints: Constraints, natural_width: f32, natural_height: f32) -> Size {
    Size::new(natural_width.clamp(constraints.min_width, constraints.max_width), natural_height.clamp(constraints.min_height, constraints.max_height))
}

/// Measures this header's display text, then constrains its own allocation only.
fn layout_band(cx: &mut LayoutContext, constraints: Constraints, label: &str, meta: Option<&str>) -> (Size, SectionSurfaceTypography) {
    let typography = SectionSurfaceTypography::for_theme(cx.theme);
    let label_run = typography.label.shape(cx.text_engine, &label_text(label));
    let meta_width = meta.map(|text| typography.meta.shape(cx.text_engine, text).width + META_GAP).unwrap_or(0.0);

    let natural_width = H_PADDING * 2.0 + label_run.width + meta_width;
    let size = constrained_size(constraints, natural_width, BAND_HEIGHT);
    (size, typography)
}

/// Emits the optional edge treatment without changing actual focus/selection.
fn paint_marker(cx: &mut PaintContext, rect: RectF, marker: SectionBandMarker) {
    if let Some(color) = marker_color(cx, marker) {
        let sf = cx.scene.scale_factor();
        let marker_rect = RectF::new(rect.x, rect.y, (2.0 / sf).max(HAIRLINE), rect.height).snap_to_physical_pixels(sf);
        cx.scene.push_rect(marker_rect, color, LAYER_CONTENT + 2, None);
    }
}

/// Adjacent graphite bands share a seam, then an interior highlight. The
/// existing header bounds and text baseline stay fixed (SPEC-HAL-012 INV-012-GRAPHITE-PIXELS).
pub(super) fn paint_header_rim(cx: &mut PaintContext, rect: RectF, highlight: Color, layer: u32) {
    let px = cx.one_px();
    if rect.height <= px || rect.width <= 0.0 {
        return;
    }
    let mut y = rect.y;
    if cx.theme.is_dark() {
        y = (rect.y * cx.scale_factor).ceil() / cx.scale_factor;
        if rect.bottom() - y < 2.0 * px {
            return;
        }
        cx.scene
            .push_rect(RectF::new(rect.x, y, rect.width, px), cx.theme.colors.borders.subtle, layer, None);
        y += px;
    }
    cx.scene.push_rect(RectF::new(rect.x, y, rect.width, px), highlight, layer, None);
}

/// Projects the existing top and bottom structural rules onto the scene grid.
fn paint_hairline(cx: &mut PaintContext, rect: RectF) {
    let sf = cx.scene.scale_factor();
    let desktop = cx.theme.is_dark() && cx.theme.colors.borders == cx.theme.stock_material_colors().borders;
    if cx.theme.is_dark() && !desktop {
        paint_header_rim(cx, rect, cx.theme.colors.borders.highlight, LAYER_CONTENT + 1);
        return;
    }
    let rect = if desktop { rect.snap_to_physical_pixels(sf) } else { rect };
    let rule = if desktop { snap_to_physical(1.0, sf).max(cx.one_px()).min(rect.height * 0.5) } else { HAIRLINE };
    let top_y = snap_to_physical(rect.y, sf);
    let y = snap_to_physical(rect.bottom() - rule, sf);
    let bottom_ink = if desktop { cx.theme.colors.borders.shadow } else { cx.theme.colors.borders.subtle };

    cx.scene
        .push_rect(RectF::new(rect.x, top_y, rect.width, rule), cx.theme.colors.borders.highlight, LAYER_CONTENT + 1, None);
    cx.scene
        .push_rect(RectF::new(rect.x, y, rect.width, rule), bottom_ink, LAYER_CONTENT + 1, None);
}

/// Shapes the display label at its settled size and existing fixed text origin.
fn paint_label(cx: &mut PaintContext, rect: RectF, label: &str, typography: SectionSurfaceTypography) {
    let run = typography.label.shape(cx.text_engine, &label_text(label));
    cx.scene
        .push_text_with_backgrounds(&run, rect.x + H_PADDING, rect.y + TEXT_TOP, cx.theme.desktop_section_ink(), vec![], LAYER_CONTENT + 2, None);
}

/// Right-aligns verbatim metadata subject to the left inset, without overlap checks.
fn paint_meta(cx: &mut PaintContext, rect: RectF, meta: &str, typography: SectionSurfaceTypography) {
    let run = typography.meta.shape(cx.text_engine, meta);
    let x = (rect.x + rect.width - H_PADDING - run.width).max(rect.x + H_PADDING);
    cx.scene
        .push_text_with_backgrounds(&run, x, rect.y + TEXT_TOP, cx.theme.colors.typography.secondary, vec![], LAYER_CONTENT + 2, None);
}

/// Paints the passive band layers, with metadata only when explicitly supplied.
fn paint_band(
    cx: &mut PaintContext,
    rect: RectF,
    label: &str,
    meta: Option<&str>,
    level: SectionBandLevel,
    marker: SectionBandMarker,
    typography: SectionSurfaceTypography,
) {
    cx.scene.push_rect(rect, band_background(cx, level), LAYER_CONTENT, None);
    paint_hairline(cx, rect);
    paint_marker(cx, rect, marker);
    paint_label(cx, rect, label, typography);

    if let Some(meta) = meta {
        paint_meta(cx, rect, meta, typography);
    }
}

/// Locates the fixed-width control slot inside the header's horizontal inset.
fn disclosure_control_slot_rect(rect: RectF) -> RectF {
    let x = rect.x + H_PADDING;
    RectF::new(x, rect.y, DISCLOSURE_CONTROL_WIDTH, rect.height)
}

/// Centers the compact control, capping its nominal edge by the slot extents.
fn disclosure_control_button_rect(slot_rect: RectF) -> RectF {
    // SPEC-HAL-351 INV-351-DISCLOSURE-3 sizes the inset control within its slot.
    let size = DISCLOSURE_BUTTON_SIZE.min(slot_rect.width.min(slot_rect.height));
    RectF::new(slot_rect.x + (slot_rect.width - size) * 0.5, slot_rect.y + (slot_rect.height - size) * 0.5, size, size)
}

fn paint_band_overlay(cx: &mut PaintContext, rect: RectF, hover_t: f32, pressed_t: f32) {
    // Hover progress independently modulates the existing band-hover palette.
    if hover_t > 0.001 {
        let mut overlay = cx.theme.colors.list.band_hover_overlay;
        overlay.a *= hover_t;
        cx.scene.push_rect(rect, overlay, LAYER_CONTENT + 1, None);
    }

    // Press progress uses the focused-overlay palette, not actual focus ownership.
    if pressed_t > 0.001 {
        let mut overlay = cx.theme.colors.list.band_focused_overlay;
        overlay.a *= pressed_t;
        cx.scene.push_rect(rect, overlay, LAYER_CONTENT + 1, None);
    }
}

/// Paints compact control chrome and delegates only the glyph to the passive painter.
fn paint_disclosure_control(cx: &mut PaintContext, rect: RectF, expanded: bool, hover_t: f32, pressed_t: f32) {
    let sf = cx.scene.scale_factor();
    let raw_button = disclosure_control_button_rect(rect);
    let button_x = snap_to_physical(raw_button.x, sf);
    let button_y = snap_to_physical(raw_button.y, sf);
    let button_rect = RectF::new(
        button_x,
        button_y,
        snap_to_physical(raw_button.x + raw_button.width, sf) - button_x,
        snap_to_physical(raw_button.y + raw_button.height, sf) - button_y,
    );

    let active_t = hover_t.max(pressed_t);
    let button_fill = cx
        .theme
        .colors
        .controls
        .background
        .lerp(cx.theme.colors.controls.background_hover, hover_t * 0.55)
        .lerp(cx.theme.colors.controls.background_pressed, pressed_t * 0.75);
    let corners = RoundedCorners::uniform(DISCLOSURE_CONTROL_RADIUS);

    cx.scene.push_rounded_rect(button_rect, button_fill, corners, LAYER_CONTENT + 2, None);

    if active_t > 0.001 {
        let mut overlay = cx.theme.colors.list.band_hover_overlay;
        overlay.a *= active_t * 0.28;
        cx.scene.push_rounded_rect(button_rect, overlay, corners, LAYER_CONTENT + 3, None);
    }

    let border = cx.theme.colors.controls.border.lerp(cx.theme.colors.controls.border_hover, active_t);
    cx.scene
        .push_border_rounded_rect(button_rect, border, cx.one_px(), corners, LAYER_CONTENT + 4, None);

    let icon_size = DISCLOSURE_ICON_BOX_SIZE.min(button_rect.width.min(button_rect.height));
    let icon_rect =
        RectF::new(button_rect.x + (button_rect.width - icon_size) * 0.5, button_rect.y + (button_rect.height - icon_size) * 0.5, icon_size, icon_size);

    paint_disclosure_indicator(cx, icon_rect, expanded, LAYER_CONTENT + 5);
}

impl WidgetDowncast for SectionBandHeader {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for SectionBandHeader {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let (size, typography) = layout_band(cx, constraints, &self.label, None);
        self.typography = typography;
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        paint_band(cx, rect, &self.label, None, self.level, self.marker, self.typography);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "SectionBandHeader"
    }
}

impl WidgetDowncast for SectionMetaHeader {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for SectionMetaHeader {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let (size, typography) = layout_band(cx, constraints, &self.label, Some(&self.meta));
        self.typography = typography;
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        paint_band(cx, rect, &self.label, Some(&self.meta), self.level, self.marker, self.typography);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "SectionMetaHeader"
    }
}

impl WidgetDowncast for DisclosureSectionHeader {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for DisclosureSectionHeader {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        self.typography = SectionSurfaceTypography::for_theme(cx.theme);
        let run = self.typography.label.shape(cx.text_engine, &label_text(&self.label));
        let natural_width = H_PADDING * 2.0 + DISCLOSURE_CONTROL_WIDTH + DISCLOSURE_CONTROL_GAP + run.width;

        let size = constrained_size(constraints, natural_width, DISCLOSURE_HEIGHT);
        self.layout_bounds = size;

        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.refresh_animation_cache(cx);
        let hover_t = self.hover_t.get();
        let pressed_t = self.pressed_t.get();

        cx.scene.push_rect(rect, cx.theme.colors.list.header_background, LAYER_CONTENT, None);
        paint_band_overlay(cx, rect, hover_t, pressed_t);
        paint_hairline(cx, rect);
        paint_marker(cx, rect, self.marker);

        let control_rect = disclosure_control_slot_rect(rect);
        paint_disclosure_control(cx, control_rect, self.expanded, hover_t, pressed_t);

        let text_rect = RectF::new(
            rect.x + H_PADDING + DISCLOSURE_CONTROL_WIDTH + DISCLOSURE_CONTROL_GAP,
            rect.y,
            (rect.width - H_PADDING * 2.0 - DISCLOSURE_CONTROL_WIDTH - DISCLOSURE_CONTROL_GAP).max(0.0),
            rect.height,
        );

        paint_label_at(cx, text_rect, &self.label, self.typography);
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Only the routed Target phase enters this header's local input handling.
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }

                    self.state = DisclosureHeaderState::Pressed;
                    if let Some(button) = pe.button {
                        cx.capture_pointer(button);
                    }

                    self.animate_pressed_to(cx, 1.0, 0.035, Easing::EaseOut);

                    true
                }
                PointerEventKind::Move => {
                    if self.state == DisclosureHeaderState::Pressed {
                        if self.pointer_inside(pe.local_pos) {
                            self.state = DisclosureHeaderState::Pressed;
                            self.animate_pressed_to(cx, 1.0, 0.035, Easing::EaseOut);
                        } else {
                            self.state = DisclosureHeaderState::Idle;
                            self.animate_pressed_to(cx, 0.0, 0.06, Easing::EaseIn);
                        }

                        return true;
                    }

                    false
                }
                PointerEventKind::Up => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }

                    let inside = self.pointer_inside(pe.local_pos);

                    // This existing request path does not require prior Pressed state.
                    if inside {
                        self.request_toggle(cx);
                    }

                    self.state = if inside { DisclosureHeaderState::Hovered } else { DisclosureHeaderState::Idle };
                    self.animate_pressed_to(cx, 0.0, 0.07, Easing::EaseIn);

                    true
                }
                _ => false,
            },
            Event::Key(ke) if !ke.is_down => {
                use crate::core::event::KeyCode;

                // The pulse records only an arm, not which activation key began it.
                let is_activation_key = matches!(ke.key_code, KeyCode::Enter | KeyCode::Space | KeyCode::Character('i'));

                if !is_activation_key || !self.keyboard_pulse_active.get() {
                    return false;
                }

                self.keyboard_pulse_active.set(false);
                self.animate_pressed_to(cx, 0.0, 0.07, Easing::EaseIn);
                self.request_toggle(cx);

                true
            }
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        true
    }

    fn accepts_keyboard_activation(&self) -> bool {
        true
    }

    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        // Do not replace an already armed local visual pulse.
        if self.keyboard_pulse_active.get() {
            return;
        }

        self.keyboard_pulse_active.set(true);
        self.state = DisclosureHeaderState::Pressed;
        self.animate_pressed_to(cx, 1.0, 0.035, Easing::EaseOut);

        // The immediate fallback needs paint demand when no animation handle exists.
        if self.pressed_anim.get().is_none() {
            cx.invalidate_paint();
        }
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        if self.state != DisclosureHeaderState::Pressed {
            self.state = DisclosureHeaderState::Hovered;
            self.animate_hover_to(cx, 1.0, 0.12, Easing::EaseOut);
        }
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        if self.state != DisclosureHeaderState::Pressed {
            self.state = DisclosureHeaderState::Idle;
            self.animate_hover_to(cx, 0.0, 0.12, Easing::EaseIn);
        }
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        // Clear only the keyboard arm and fade pressed progress; keep expansion external.
        self.keyboard_pulse_active.set(false);
        self.animate_pressed_to(cx, 0.0, 0.07, Easing::EaseIn);
    }

    fn on_mount(&mut self) {
        // Reset local interaction/animation custody without changing the display flag.
        self.state = DisclosureHeaderState::Idle;
        self.hover_t.set(0.0);
        self.hover_anim.set(None);
        self.pressed_t.set(0.0);
        self.pressed_anim.set(None);
        self.keyboard_pulse_active.set(false);
    }

    fn needs_animation(&self) -> bool {
        self.hover_anim.get().is_some() || self.pressed_anim.get().is_some()
    }

    fn focus_indicator_geometry(&self, own_rect: RectF) -> FocusIndicatorGeometry {
        // Normal focus projection targets the compact control, not the whole hit row.
        FocusIndicatorGeometry {
            rect:   disclosure_control_button_rect(disclosure_control_slot_rect(own_rect)),
            radius: DISCLOSURE_CONTROL_RADIUS,
        }
    }

    fn paints_own_focus_indicator(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "DisclosureSectionHeader"
    }
}

/// Paints the disclosure label at its allocated origin, with no second left inset.
fn paint_label_at(cx: &mut PaintContext, rect: RectF, label: &str, typography: SectionSurfaceTypography) {
    let run = typography.label.shape(cx.text_engine, &label_text(label));
    cx.scene
        .push_text_with_backgrounds(&run, rect.x, rect.y + TEXT_TOP, cx.theme.colors.typography.primary, vec![], LAYER_CONTENT + 2, None);
}
