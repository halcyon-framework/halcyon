//! Retained dense readouts and the configurable compact readout controls.
//!
//! Dense widgets own supplied text and optionally participate in read-only
//! selection through the existing focus, pointer and clipboard owners. Their
//! shared typography/selection geometry follows HAL350. StatusBadge and
//! LabelValueReadout use that SPEC's separately adopted compact scopes; their
//! configurable metrics do not replace the older dense recipes.

mod compact;
mod indicators;
/// Single-surface compact controls with optional ordinary discrete activation.
pub use compact::{LabelValueReadout, StatusBadge};
pub use indicators::{Priority, PriorityBadge, ReadoutContentError, StatusMarker, StatusMarkerPresentation, ValueEmphasis, ValueReadout, ValueReadoutSize};

// INV-READOUT-GEOM-1: These dense painters retain their existing table-like
// geometry: 22px data rows, 24px headers/strips, 34px status cells and structural
// hairlines. This local recipe does not define the configurable compact controls.

use crate::{
    core::{
        event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        paint::{Color, ZIndex},
        text_engine::{TextEngine, UiText},
        text_selection::{ReadOnlyTextSelection, TextSelectionPolicy, hit_test_run, selection_spans},
        theme::Theme,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::tooltip::TooltipPayload,
    platform::font_manager::DesktopFont,
    utils::id::WidgetInternalId,
};

/// Text overflow policy for the dense readout families.
///
/// The default is [`Self::Ellipsis`]. Fitting uses existing shaping and UTF-8
/// character boundaries, not word-, grapheme- or locale-aware truncation; paint
/// clips the resulting run to its text region in either mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadoutTextOverflow {
    /// Keep the full run and clip it to the text region without a suffix.
    Clip,

    /// Fit a source prefix and append the three-dot suffix `...` when needed.
    /// If even the suffix does not fit, the fitted display is empty.
    Ellipsis,
}

impl Default for ReadoutTextOverflow {
    fn default() -> Self {
        Self::Ellipsis
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ReadoutTypography {
    /// HAL350 label size derived from the current theme's base size.
    label_size: f32,

    /// Corresponding value size, shared by dense paint and selection geometry.
    value_size: f32,

    /// Label clip height covering both the fallback and observed line metrics.
    label_line_height: f32,

    desktop: bool,
}

impl ReadoutTypography {
    fn from_base_font_size(base_font_size: f32) -> Self {
        let label_size = (base_font_size - 2.0).max(10.0).round();
        let value_size = (base_font_size - 1.0).max(11.0).round();

        Self {
            label_size,
            value_size,
            label_line_height: (label_size * 1.2).ceil().max(label_size.ceil() + 2.0),
            desktop: false,
        }
    }

    fn for_theme(text_engine: &mut dyn TextEngine, theme: &Theme) -> Self {
        let mut typography = Self::from_base_font_size(theme.typography.font_size);
        if theme.density != crate::core::theme::DensityMode::Intermediate30 {
            typography.label_size = (theme.typography.font_size - 1.0).max(10.0).round();
            typography.value_size = theme.typography.font_size.max(11.0).round();
        }
        typography.desktop = true;
        let metrics = typography.label_font().metrics(text_engine);
        typography.label_line_height = metrics.line_height.ceil().max(typography.label_line_height);
        typography
    }

    fn label_font(self) -> UiText {
        UiText::new(self.label_size, self.desktop.then_some(DesktopFont::Regular))
    }

    fn value_font(self, tone: Option<StatusGridTone>) -> UiText {
        let role = if tone == Some(StatusGridTone::Error) { DesktopFont::Bold } else { DesktopFont::Medium };
        UiText::new(self.value_size, self.desktop.then_some(role))
    }

    fn label_region_height(&self) -> f32 {
        self.label_line_height
    }
}

impl Default for ReadoutTypography {
    fn default() -> Self {
        Self::from_base_font_size(13.0)
    }
}

/// Opaque description of one dense readout text/selection region.
///
/// Construction and fields belong to the readout implementation. This public
/// type is not an API for creating another widget, hit owner or text editor.
#[derive(Debug, Clone)]
pub struct ReadoutTextRegion {
    /// Positional key in the owning readout's current data/layout.
    key: u64,

    /// Widget-local text rectangle used by the retained selection owner.
    rect: RectF,

    /// Full owned source text, including bytes hidden by fitting or clipping.
    text: String,

    /// Face and size matching this region's paint projection.
    font: UiText,

    /// Fitting policy used for both paint and text-position hit testing.
    overflow: ReadoutTextOverflow,
}

impl ReadoutTextRegion {
    fn new(key: u64, rect: RectF, text: impl Into<String>, font: UiText, overflow: ReadoutTextOverflow) -> Self {
        Self {
            key,
            rect,
            text: text.into(),
            font,
            overflow,
        }
    }
}

struct FittedText {
    /// Shaped display string, possibly containing the synthetic three-dot suffix.
    display: String,

    /// Visible source-prefix length in bytes, excluding the synthetic suffix.
    source_len: usize,
}

fn readout_key(kind: u64, a: usize, b: usize, c: usize) -> u64 {
    (kind << 56) | ((a as u64) << 32) | ((b as u64) << 16) | c as u64
}

fn readout_table_key(kind: usize, row: usize, column: usize) -> u64 {
    readout_key(kind as u64 + 1, row, column, 0)
}

fn status_grid_key(kind: usize, index: usize) -> u64 {
    readout_key(kind as u64 + 10, index, 0, 0)
}

fn key_value_strip_key(kind: usize, index: usize) -> u64 {
    readout_key(kind as u64 + 20, index, 0, 0)
}

fn selection_enabled(policy: TextSelectionPolicy) -> bool {
    policy != TextSelectionPolicy::Disabled
}

fn one_physical_px(scale: f32) -> f32 {
    1.0 / scale
}

fn finite_readout_width(constraints: Constraints, natural_width: f32) -> f32 {
    let width = if constraints.max_width.is_finite() { constraints.max_width } else { natural_width };
    width.max(constraints.min_width).min(constraints.max_width).max(0.0)
}

fn readout_border(cx: &mut PaintContext, rect: RectF, color: Color, z: ZIndex) {
    let px = one_physical_px(cx.scene.scale_factor());
    cx.scene.push_border_rect(rect, color, px, z, None);
}

fn readout_horizontal_rule(cx: &mut PaintContext, x: f32, y: f32, width: f32, color: Color, z: ZIndex) {
    let scale = cx.scene.scale_factor();
    let x0 = snap_to_physical(x, scale);
    let x1 = snap_to_physical(x + width, scale);
    let y0 = snap_to_physical(y, scale);

    cx.scene
        .push_rect(RectF::new(x0, y0, (x1 - x0).max(0.0), one_physical_px(scale)), color, z, None);
}

fn readout_text_region(
    cx: &mut PaintContext,
    rect: RectF,
    text: &str,
    font: UiText,
    color: Color,
    overflow: ReadoutTextOverflow,
    selection: Option<&ReadOnlyTextSelection>,
) {
    let fitted = fit_readout_text(cx.text_engine, text, font, rect.width, overflow);
    let run = font.shape(cx.text_engine, &fitted.display);

    let highlight_spans = selection
        .and_then(|sel| {
            // Highlight only source bytes in the visible prefix, never the synthetic suffix.
            if !sel.has_selection() {
                return None;
            }

            let (start, end) = sel.range();
            let visible_start = start.min(fitted.source_len);
            let visible_end = end.min(fitted.source_len);

            if visible_start >= visible_end {
                return None;
            }

            Some(selection_spans(&run, visible_start, visible_end, run.height, 0.0, cx.theme.text_selection_color()))
        })
        .unwrap_or_default();

    cx.scene.begin_clip(rect, None);
    let y = rect.y + ((rect.height - run.height) * 0.5).max(0.0);

    if highlight_spans.is_empty() {
        cx.text_engine.draw(&run, rect.x, y, color, crate::core::paint::LAYER_CONTENT + 1, cx.scene);
    } else {
        cx.text_engine
            .draw_with_backgrounds(&run, rect.x, y, color, highlight_spans, crate::core::paint::LAYER_CONTENT + 1, cx.scene);
    }

    cx.scene.end_clip();
}

// Keep visible source-byte coverage separate from the synthetic suffix.
fn fit_readout_text(text_engine: &mut dyn TextEngine, text: &str, font: UiText, width: f32, overflow: ReadoutTextOverflow) -> FittedText {
    // No source text is visible without positive width and nonempty content.
    if width <= 0.0 || text.is_empty() {
        return FittedText {
            display:    String::new(),
            source_len: 0,
        };
    }

    // Clip preserves the full source; the paint region supplies the clipping boundary.
    if overflow == ReadoutTextOverflow::Clip {
        return FittedText {
            display:    text.to_string(),
            source_len: text.len(),
        };
    }

    let full = font.shape(text_engine, text);

    // A fitting full run needs no synthetic suffix.
    if full.width <= width {
        return FittedText {
            display:    text.to_string(),
            source_len: text.len(),
        };
    }

    let suffix = "...";

    // Do not emit a suffix that already exceeds the available region.
    if font.shape(text_engine, suffix).width > width {
        return FittedText {
            display:    String::new(),
            source_len: 0,
        };
    }

    // Prefix search cuts only at UTF-8 character boundaries.
    let mut boundaries: Vec<usize> = text.char_indices().map(|(idx, _)| idx).collect();
    boundaries.push(text.len());
    let mut lo = 0usize;
    let mut hi = boundaries.len() - 1;

    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let source_len = boundaries[mid];
        let candidate = format!("{}{}", &text[..source_len], suffix);

        if font.shape(text_engine, &candidate).width <= width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }

    let source_len = boundaries[lo];

    FittedText {
        display: format!("{}{}", &text[..source_len], suffix),
        source_len,
    }
}

fn text_offset_for_region(cx: &mut EventContext<'_>, region: &ReadoutTextRegion, x: f32) -> usize {
    let local_x = (x - region.rect.x).max(0.0);
    let fitted = fit_readout_text(cx.text_engine(), &region.text, region.font, region.rect.width, region.overflow);
    let run = region.font.shape(cx.text_engine(), &fitted.display);
    let offset = hit_test_run(&run, local_x);

    if offset >= fitted.source_len { region.text.len() } else { offset }
}

fn handle_readout_selection(
    policy: TextSelectionPolicy,
    active_key: &mut Option<u64>,
    selection: &mut ReadOnlyTextSelection,
    hit_region: Option<ReadoutTextRegion>,
    active_region: Option<ReadoutTextRegion>,
    cx: &mut EventContext<'_>,
    event: &Event,
    phase: EventPhase,
) -> bool {
    if !selection_enabled(policy) {
        return false;
    }

    match event {
        Event::Pointer(pe)
            if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                && matches!(pe.kind, PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick)
                && pe.button == Some(PointerButton::Primary) =>
        {
            let Some(region) = hit_region else {
                return false;
            };

            selection.set_text(region.text.clone());
            *active_key = Some(region.key);

            let offset = text_offset_for_region(cx, &region, pe.local_pos.0);
            let shift = pe.modifiers.shift;
            let click_count = match pe.kind {
                PointerEventKind::DoubleClick => 2,
                PointerEventKind::TripleClick => 3,
                _ => cx.click_count(),
            };

            if selection.pointer_down(offset, click_count, shift, cx.has_pointer_capture(), shift) {
                cx.request_focus();
                cx.capture_pointer(PointerButton::Primary);
                return true;
            }

            false
        }
        Event::Pointer(pe) if (phase == EventPhase::Target || phase == EventPhase::Bubble) && pe.kind == PointerEventKind::Move => {
            if !selection.is_dragging() {
                return false;
            }

            let Some(region) = active_region else {
                return false;
            };

            let offset = text_offset_for_region(cx, &region, pe.local_pos.0);
            selection.pointer_move(offset);

            true
        }
        Event::Pointer(pe)
            if (phase == EventPhase::Target || phase == EventPhase::Bubble) && pe.kind == PointerEventKind::Up && pe.button == Some(PointerButton::Primary) =>
        {
            if selection.is_dragging() {
                selection.pointer_up();
                cx.release_pointer();
                return true;
            }

            false
        }
        Event::Key(ke) if phase == EventPhase::Target && ke.is_down && ke.key_code == KeyCode::Escape => {
            if selection.has_selection() {
                selection.clear();
                *active_key = None;
                return true;
            }

            false
        }
        Event::Text(te) if phase == EventPhase::Target => {
            #[cfg(target_os = "macos")]
            let shortcut_mod = te.modifiers.meta;
            #[cfg(not(target_os = "macos"))]
            let shortcut_mod = te.modifiers.ctrl;

            if !shortcut_mod {
                return false;
            }

            match te.text.as_str() {
                "c" | "C" => {
                    if let Some(text) = selection.copy_to_clipboard() {
                        cx.clipboard_set_text(&text);
                        return true;
                    }

                    false
                }
                "a" | "A" => {
                    if active_key.is_some() {
                        selection.select_all();
                        return true;
                    }

                    false
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// An owned column title and raw proportional base width for [`ReadoutTable`].
///
/// The current painter scales these bases together; this is not a validated
/// fixed-width allocation or an independent child widget.
#[derive(Clone, Debug)]
pub struct ReadoutColumn {
    /// Owned header text.
    title: String,

    /// Unvalidated base used by the table's existing width projection.
    width: f32,
}

impl ReadoutColumn {
    /// Own the title and store the proportional base width without validation.
    pub fn new(title: impl Into<String>, width: f32) -> Self {
        Self { title: title.into(), width }
    }
}

/// Owned table text with a primary-versus-secondary ink choice.
///
/// The strong/plain distinction does not select a different font weight.
#[derive(Clone, Debug)]
pub struct ReadoutCell {
    /// Owned source text for fitting, paint and optional read-only selection.
    text: String,

    /// Select primary ink when true, secondary ink otherwise.
    strong: bool,
}

impl ReadoutCell {
    /// Own the text and select primary ink for `strong`, secondary ink otherwise.
    /// This flag does not change font weight.
    pub fn new(text: impl Into<String>, strong: bool) -> Self {
        Self { text: text.into(), strong }
    }

    /// Own the text as a secondary-ink cell, without a font-weight change.
    pub fn plain(text: impl Into<String>) -> Self {
        Self::new(text, false)
    }

    /// Own the text as a primary-ink cell, without a font-weight change.
    pub fn strong(text: impl Into<String>) -> Self {
        Self::new(text, true)
    }
}

/// Retained compact table with owned columns/rows and optional read-only selection.
///
/// The default is clipped/ellipsized text with selection disabled. Enabling
/// selection uses the existing real focus/capture/clipboard path; it does not
/// turn cells into editors or child widgets. Paint zips each row with columns,
/// so unequal row lengths retain that existing interpretation. Data setters do
/// not independently schedule layout or frames.
pub struct ReadoutTable {
    /// Retained identity preserved by configuration and data replacement.
    id: WidgetInternalId,

    /// Owned column titles and proportional width bases.
    columns: Vec<ReadoutColumn>,

    /// Owned rows, interpreted positionally against the configured columns.
    rows: Vec<Vec<ReadoutCell>>,

    /// Shared fitting policy for paint and selection hits.
    overflow: ReadoutTextOverflow,

    /// Opt-in read-only selection policy; disabled by default.
    selection_policy: TextSelectionPolicy,

    /// Current positional text-region key, not an application record identity.
    active_selection_key: Option<u64>,

    /// Selection state owned by this one retained widget.
    text_selection: ReadOnlyTextSelection,

    /// Last Layout allocation used to reconstruct local selection regions.
    layout_size: Size,
    header_font: UiText,
    cell_font:   UiText,
}

impl ReadoutTable {
    /// Allocate a fresh identity and own the columns/rows, with a header band,
    /// zebra rows, default Ellipsis overflow and disabled selection.
    pub fn new(columns: Vec<ReadoutColumn>, rows: Vec<Vec<ReadoutCell>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            columns,
            rows,
            overflow: ReadoutTextOverflow::default(),
            selection_policy: TextSelectionPolicy::Disabled,
            active_selection_key: None,
            text_selection: ReadOnlyTextSelection::disabled(),
            layout_size: Size::zero(),
            header_font: UiText::new(10.5, None),
            cell_font: UiText::new(12.0, None),
        }
    }

    /// Store the overflow policy while retaining this widget's identity and data.
    pub fn with_overflow(mut self, overflow: ReadoutTextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Set the existing read-only selection policy without replacing the widget.
    /// Enabled selection participates in ordinary focus, capture and clipboard
    /// handling; this is not an editing API.
    pub fn with_selection_policy(mut self, policy: TextSelectionPolicy) -> Self {
        self.selection_policy = policy;
        self.text_selection.set_policy(policy);
        self
    }

    /// Replace owned rows and refresh the current positional selection's source
    /// text, or clear it if the region disappears. Identity and columns remain;
    /// the setter does not independently invalidate layout or schedule a frame.
    pub fn set_rows(&mut self, rows: Vec<Vec<ReadoutCell>>) {
        self.rows = rows;
        self.refresh_active_selection_text();
    }

    fn natural_width(&self) -> f32 {
        let column_width: f32 = self.columns.iter().map(|column| column.width).sum();
        column_width + 16.0
    }

    /// Paint the current data, header/zebra recipe, clipping and optional
    /// selection through the supplied context at `rect`.
    ///
    /// This creates no additional widget, layout or input owner. Painting at a
    /// different rectangle does not retarget the stored Layout-based hit regions.
    pub fn paint_table(&self, cx: &mut PaintContext, rect: RectF) {
        let colors = &cx.theme.colors;
        let header_h = 24.0;
        let row_h = 22.0;
        let pad_x = 8.0;
        let total_width: f32 = self.columns.iter().map(|column| column.width).sum();
        let scale = if total_width > 0.0 { ((rect.width - pad_x * 2.0) / total_width).max(0.35) } else { 1.0 };

        cx.scene.push_rect(rect, colors.surfaces.base0, 1, None);
        readout_border(cx, rect, colors.borders.subtle, 4);
        cx.scene
            .push_rect(RectF::new(rect.x + 1.0, rect.y + 1.0, rect.width - 2.0, header_h), colors.surfaces.level2, 2, None);
        readout_horizontal_rule(cx, rect.x + 1.0, rect.y + header_h, rect.width - 2.0, colors.borders.default, 4);

        let mut x = rect.x + pad_x;

        for (column_index, column) in self.columns.iter().enumerate() {
            let width = column.width * scale;

            readout_text_region(
                cx,
                RectF::new(x, rect.y + 3.0, width - 4.0, header_h - 6.0),
                &column.title,
                self.header_font,
                colors.typography.primary,
                self.overflow,
                self.selection_for_key(readout_table_key(0, 0, column_index)),
            );

            x += width;
        }

        for (row_index, row) in self.rows.iter().enumerate() {
            let y = rect.y + header_h + row_index as f32 * row_h + 1.0;
            let fill = if row_index % 2 == 0 { colors.surfaces.level1 } else { colors.surfaces.base0 };

            cx.scene.push_rect(RectF::new(rect.x + 1.0, y, rect.width - 2.0, row_h), fill, 1, None);
            readout_horizontal_rule(cx, rect.x + 1.0, y + row_h - 1.0, rect.width - 2.0, colors.borders.subtle, 3);

            let mut x = rect.x + pad_x;

            for (column_index, (cell, column)) in row.iter().zip(self.columns.iter()).enumerate() {
                let width = column.width * scale;
                let color = if cell.strong { colors.typography.primary } else { colors.typography.secondary };

                readout_text_region(
                    cx,
                    RectF::new(x, y + 2.0, width - 4.0, row_h - 4.0),
                    &cell.text,
                    self.cell_font,
                    color,
                    self.overflow,
                    self.selection_for_key(readout_table_key(1, row_index, column_index)),
                );

                x += width;
            }
        }
    }

    fn selection_for_key(&self, key: u64) -> Option<&ReadOnlyTextSelection> {
        if self.active_selection_key == Some(key) { Some(&self.text_selection) } else { None }
    }

    fn text_region_at(&self, x: f32, y: f32) -> Option<ReadoutTextRegion> {
        self.text_region_matching(|_, rect| rect.contains_point(x, y))
    }

    fn text_region_by_key(&self, key: u64) -> Option<ReadoutTextRegion> {
        self.text_region_matching(|candidate, _| candidate == key)
    }

    fn refresh_active_selection_text(&mut self) {
        let Some(key) = self.active_selection_key else {
            return;
        };

        // Resolve the retained positional key against the current collection.
        if let Some(region) = self.text_region_by_key(key) {
            self.text_selection.set_text(region.text);
        } else {
            self.active_selection_key = None;
            self.text_selection.clear();
        }
    }

    fn text_region_matching(&self, mut matches: impl FnMut(u64, RectF) -> bool) -> Option<ReadoutTextRegion> {
        let rect = RectF::new(0.0, 0.0, self.layout_size.width, self.layout_size.height);
        let header_h = 24.0;
        let row_h = 22.0;
        let pad_x = 8.0;
        let total_width: f32 = self.columns.iter().map(|column| column.width).sum();
        let scale = if total_width > 0.0 { ((rect.width - pad_x * 2.0) / total_width).max(0.35) } else { 1.0 };

        let mut x = rect.x + pad_x;

        for (column_index, column) in self.columns.iter().enumerate() {
            let width = column.width * scale;
            let text_rect = RectF::new(x, rect.y + 3.0, width - 4.0, header_h - 6.0);
            let key = readout_table_key(0, 0, column_index);

            if matches(key, text_rect) {
                return Some(ReadoutTextRegion::new(key, text_rect, column.title.clone(), self.header_font, self.overflow));
            }

            x += width;
        }

        for (row_index, row) in self.rows.iter().enumerate() {
            let y = rect.y + header_h + row_index as f32 * row_h + 1.0;
            let mut x = rect.x + pad_x;

            for (column_index, (cell, column)) in row.iter().zip(self.columns.iter()).enumerate() {
                let width = column.width * scale;
                let text_rect = RectF::new(x, y + 2.0, width - 4.0, row_h - 4.0);
                let key = readout_table_key(1, row_index, column_index);

                if matches(key, text_rect) {
                    return Some(ReadoutTextRegion::new(key, text_rect, cell.text.clone(), self.cell_font, self.overflow));
                }

                x += width;
            }
        }

        None
    }

    fn clear_active_selection(&mut self) -> bool {
        if self.active_selection_key.is_none() && !self.text_selection.has_selection() && !self.text_selection.is_dragging() {
            return false;
        }

        self.active_selection_key = None;
        self.text_selection.clear();

        true
    }
}

impl WidgetDowncast for ReadoutTable {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ReadoutTable {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        self.header_font = cx.theme.ui_value(12.0);
        self.cell_font = cx.theme.ui_body(12.0);
        let height = 24.0 + self.rows.len() as f32 * 22.0 + 2.0;
        self.layout_size = Size::new(finite_readout_width(constraints, self.natural_width()), height);

        LayoutResult::fit(self.layout_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.paint_table(cx, rect);
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        let (hit_region, active_region) = match event {
            Event::Pointer(pe) => (self.text_region_at(pe.local_pos.0, pe.local_pos.1), self.active_selection_key.and_then(|key| self.text_region_by_key(key))),
            _ => (None, self.active_selection_key.and_then(|key| self.text_region_by_key(key))),
        };

        handle_readout_selection(self.selection_policy, &mut self.active_selection_key, &mut self.text_selection, hit_region, active_region, cx, event, phase)
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        selection_enabled(self.selection_policy)
    }

    fn focusable(&self) -> bool {
        selection_enabled(self.selection_policy)
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.clear_active_selection();
    }

    fn clear_read_only_text_selection(&mut self) -> bool {
        self.clear_active_selection()
    }

    fn debug_type_name(&self) -> &'static str {
        "ReadoutTable"
    }
}

/// Owned label/value data and optional informational decoration for [`StatusGrid`].
#[derive(Clone, Debug)]
pub struct StatusGridCell {
    /// Owned field caption.
    label: String,

    /// Owned displayed value, independent of tone.
    value: String,

    /// Optional text payload registered with the caller's tooltip context.
    tooltip: Option<TooltipPayload>,

    /// Explicit auxiliary meaning supplied by the caller, never inferred.
    tone: Option<StatusGridTone>,
}

impl StatusGridCell {
    /// Own the label/value strings with no tooltip or tone.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label:   label.into(),
            value:   value.into(),
            tooltip: None,
            tone:    None,
        }
    }

    /// Replace this cell's optional tooltip with the supplied owned text.
    pub fn with_tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(TooltipPayload::Text(tooltip.into()));
        self
    }

    /// Replace the optional auxiliary tone without interpreting or changing text.
    pub fn with_tone(mut self, tone: StatusGridTone) -> Self {
        self.tone = Some(tone);
        self
    }
}

/// Owned label/value data for a full-width [`StatusGrid`] row.
#[derive(Clone, Debug)]
pub struct StatusGridWideRow {
    /// Owned row caption.
    label: String,

    /// Owned row value.
    value: String,

    /// Optional informational text payload for the caller's tooltip context.
    tooltip: Option<TooltipPayload>,

    /// Optional caller-supplied meaning, independent of the value's contents.
    tone: Option<StatusGridTone>,
}

impl StatusGridWideRow {
    /// Own the row's label/value with no tooltip or tone.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label:   label.into(),
            value:   value.into(),
            tooltip: None,
            tone:    None,
        }
    }

    /// Replace this row's optional tooltip with the supplied owned text.
    pub fn with_tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(TooltipPayload::Text(tooltip.into()));
        self
    }

    /// Replace the optional auxiliary tone without interpreting or changing text.
    pub fn with_tone(mut self, tone: StatusGridTone) -> Self {
        self.tone = Some(tone);
        self
    }
}

/// Owned label/value data for the repeated metric band of [`StatusGrid`].
#[derive(Clone, Debug)]
pub struct StatusGridMetric {
    /// Owned metric caption.
    label: String,

    /// Owned displayed value, without numeric parsing or status inference.
    value: String,

    /// Optional informational text registered with the caller's tooltip context.
    tooltip: Option<TooltipPayload>,

    /// Explicit auxiliary tone, independent of the strings.
    tone: Option<StatusGridTone>,
}

impl StatusGridMetric {
    /// Own the metric's label/value with no tooltip or tone.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label:   label.into(),
            value:   value.into(),
            tooltip: None,
            tone:    None,
        }
    }

    /// Replace this metric's optional tooltip with the supplied owned text.
    pub fn with_tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(TooltipPayload::Text(tooltip.into()));
        self
    }

    /// Replace the optional auxiliary tone without interpreting or changing text.
    pub fn with_tone(mut self, tone: StatusGridTone) -> Self {
        self.tone = Some(tone);
        self
    }
}

/// Caller-selected auxiliary decoration resolved through theme semantic roles.
///
/// Tone does not parse the value, infer application state or replace its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusGridTone {
    /// Use the theme's informational semantic color.
    Info,

    /// Use the theme's success semantic color.
    Success,

    /// Use the theme's warning semantic color.
    Warning,

    /// Use the theme's error semantic color.
    Error,
}

/// Geometry used to present an explicit [`StatusGridTone`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusGridTonePresentation {
    /// Default value-leading square, reserving the existing marker/gap space
    /// from that value's text rectangle.
    #[default]
    InlineMarker,

    /// A narrow semantic rail along the owning item's left edge.
    EdgeRail,
}

const STATUS_GRID_MARKER_SIZE: f32 = 5.0;
const STATUS_GRID_MARKER_GAP: f32 = 5.0;
const STATUS_GRID_RAIL_WIDTH: f32 = 3.0;

fn status_grid_value_text_rect(rect: RectF, tone: Option<StatusGridTone>, presentation: StatusGridTonePresentation) -> RectF {
    if tone.is_none() || presentation == StatusGridTonePresentation::EdgeRail {
        return rect;
    }

    let reserve = STATUS_GRID_MARKER_SIZE + STATUS_GRID_MARKER_GAP;
    RectF::new(rect.x + reserve, rect.y, (rect.width - reserve).max(0.0), rect.height)
}

fn status_grid_marker_rect(rect: RectF) -> RectF {
    RectF::new(rect.x, rect.y + ((rect.height - STATUS_GRID_MARKER_SIZE) * 0.5).max(0.0), STATUS_GRID_MARKER_SIZE, STATUS_GRID_MARKER_SIZE)
}

fn status_grid_tone_rect(item_rect: RectF, value_rect: RectF, presentation: StatusGridTonePresentation) -> RectF {
    match presentation {
        StatusGridTonePresentation::InlineMarker => status_grid_marker_rect(value_rect),
        StatusGridTonePresentation::EdgeRail => RectF::new(item_rect.x, item_rect.y, STATUS_GRID_RAIL_WIDTH.min(item_rect.width), item_rect.height),
    }
}

fn status_grid_tone_color(cx: &PaintContext, tone: StatusGridTone) -> Color {
    match tone {
        StatusGridTone::Info => cx.theme.colors.semantic.info,
        StatusGridTone::Success => cx.theme.colors.semantic.success,
        StatusGridTone::Warning => cx.theme.colors.semantic.warning,
        StatusGridTone::Error => cx.theme.colors.semantic.error,
    }
}

fn paint_status_grid_value(
    cx: &mut PaintContext,
    item_rect: RectF,
    rect: RectF,
    value: &str,
    font: UiText,
    overflow: ReadoutTextOverflow,
    tone: Option<StatusGridTone>,
    presentation: StatusGridTonePresentation,
    selection: Option<&ReadOnlyTextSelection>,
) {
    if let Some(tone) = tone {
        cx.scene
            .push_rect(status_grid_tone_rect(item_rect, rect, presentation), status_grid_tone_color(cx, tone), 5, None);
    }

    readout_text_region(cx, status_grid_value_text_rect(rect, tone, presentation), value, font, cx.theme.colors.typography.primary, overflow, selection);
}

fn status_grid_cell_label_rect(cell: RectF, typography: ReadoutTypography) -> RectF {
    let height = typography.label_region_height();
    RectF::new(cell.x + 7.0, cell.y + 10.0 - height * 0.5, cell.width - 14.0, height)
}

fn status_grid_wide_label_rect(row_rect: RectF, typography: ReadoutTypography) -> RectF {
    let height = typography.label_region_height();
    RectF::new(row_rect.x + 7.0, row_rect.y + 13.0 - height * 0.5, 82.0, height)
}

fn register_status_grid_tooltip(cx: &mut PaintContext, rect: RectF, tooltip: Option<&TooltipPayload>) {
    if let Some(tooltip) = tooltip {
        cx.register_tooltip(rect, tooltip.clone());
    }
}

/// Retained status dashboard with owned data and optional read-only text selection.
///
/// Defaults to three columns, InlineMarker tones and Ellipsis, with no wide rows
/// or metric band and selection disabled. HAL350's dense typography/selection
/// rule remains separate from the configurable compact controls. Enabled
/// selection uses the ordinary focus/capture/clipboard owner; no field editing,
/// domain-state inference or independent frame scheduling is added.
pub struct StatusGrid {
    /// Retained identity, independent of collection replacement.
    id: WidgetInternalId,

    /// Stored cell-column count, clamped to at least one by configuration.
    columns: usize,

    /// Owned regular cells in display order.
    cells: Vec<StatusGridCell>,

    /// Owned full-width rows after the cells.
    wide_rows: Vec<StatusGridWideRow>,

    /// Owned repeated metric band after the wide rows.
    metrics: Vec<StatusGridMetric>,

    /// Marker-versus-edge geometry for explicit tones.
    tone_presentation: StatusGridTonePresentation,

    /// Fitting policy shared by paint and selection hit regions.
    overflow: ReadoutTextOverflow,

    /// Existing opt-in read-only selection policy.
    selection_policy: TextSelectionPolicy,

    /// Positional key into the current collections, not a model identity.
    active_selection_key: Option<u64>,

    /// One selection owned by this retained grid.
    text_selection: ReadOnlyTextSelection,

    /// Last Layout allocation used by local selection geometry.
    layout_size: Size,

    /// Last Layout-resolved font/line metrics for matching selection regions.
    typography: ReadoutTypography,
}

impl StatusGrid {
    /// Allocate a fresh identity and own the supplied cells with three columns,
    /// empty wide rows/metrics, InlineMarker/Ellipsis and disabled selection.
    pub fn new(cells: Vec<StatusGridCell>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            columns: 3,
            cells,
            wide_rows: Vec::new(),
            metrics: Vec::new(),
            tone_presentation: StatusGridTonePresentation::default(),
            overflow: ReadoutTextOverflow::default(),
            selection_policy: TextSelectionPolicy::Disabled,
            active_selection_key: None,
            text_selection: ReadOnlyTextSelection::disabled(),
            layout_size: Size::zero(),
            typography: ReadoutTypography::default(),
        }
    }

    /// Store at least one status-cell column, preserving identity and data.
    pub fn with_columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

    /// Replace the owned full-width rows in this builder, preserving identity.
    pub fn with_wide_rows(mut self, rows: Vec<StatusGridWideRow>) -> Self {
        self.wide_rows = rows;
        self
    }

    /// Replace the owned metric band in this builder, preserving identity.
    pub fn with_metrics(mut self, metrics: Vec<StatusGridMetric>) -> Self {
        self.metrics = metrics;
        self
    }

    /// Store the explicit tone presentation without inferring any item tone.
    pub fn with_tone_presentation(mut self, presentation: StatusGridTonePresentation) -> Self {
        self.tone_presentation = presentation;
        self
    }

    /// Store the dense text fitting/clipping policy, preserving identity and data.
    pub fn with_overflow(mut self, overflow: ReadoutTextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Set the existing read-only selection policy on the same retained widget.
    /// Enabled selection uses ordinary focus, capture and clipboard handling.
    pub fn with_selection_policy(mut self, policy: TextSelectionPolicy) -> Self {
        self.selection_policy = policy;
        self.text_selection.set_policy(policy);
        self
    }

    /// Replace owned cells and refresh the current positional selection's text,
    /// or clear it if absent. Identity remains; no independent layout/frame
    /// scheduling is performed.
    pub fn set_cells(&mut self, cells: Vec<StatusGridCell>) {
        self.cells = cells;
        self.refresh_active_selection_text();
    }

    /// Replace owned wide rows and refresh positional selection text, clearing
    /// it if absent. This preserves identity without independent frame admission.
    pub fn set_wide_rows(&mut self, rows: Vec<StatusGridWideRow>) {
        self.wide_rows = rows;
        self.refresh_active_selection_text();
    }

    /// Replace owned metrics and refresh positional selection text, clearing it
    /// if absent. This does not independently schedule layout or a frame.
    pub fn set_metrics(&mut self, metrics: Vec<StatusGridMetric>) {
        self.metrics = metrics;
        self.refresh_active_selection_text();
    }

    /// Replace all three owned collections before one positional-selection
    /// refresh. This is a local setter, not an external publication transaction
    /// or independent layout/frame scheduler; the retained identity is unchanged.
    pub fn set_readout(&mut self, cells: Vec<StatusGridCell>, wide_rows: Vec<StatusGridWideRow>, metrics: Vec<StatusGridMetric>) {
        self.cells = cells;
        self.wide_rows = wide_rows;
        self.metrics = metrics;
        self.refresh_active_selection_text();
    }

    /// Compute the existing content/configuration height from columns and item
    /// counts. This measurement is independent of parent layout constraints.
    pub fn natural_height(&self) -> f32 {
        status_grid_height(self.columns, self.cells.len(), self.wide_rows.len(), !self.metrics.is_empty())
    }

    fn natural_width(&self) -> f32 {
        let columns = self.columns.max(1);
        let pad = 8.0;
        let gap = 6.0;
        pad * 2.0 + columns as f32 * 80.0 + gap * columns.saturating_sub(1) as f32
    }

    /// Paint this widget's current configuration, data and selection into `rect`
    /// through the caller's scene, text and tooltip context.
    ///
    /// No new node/input/layout owner is created. An arbitrary paint rectangle
    /// does not retarget the widget's stored Layout-based selection hit regions.
    pub fn paint_readout(&self, cx: &mut PaintContext, rect: RectF) {
        Self::paint_snapshot_with_selection(
            cx,
            rect,
            self.columns,
            &self.cells,
            &self.wide_rows,
            &self.metrics,
            self.tone_presentation,
            self.overflow,
            self.active_selection_key,
            Some(&self.text_selection),
        );
    }

    /// Paint borrowed data without constructing a retained widget or selection.
    ///
    /// Uses InlineMarker tones and Ellipsis with the existing minimum-one column
    /// rule. Scene/text projection and any item tooltip registration still use
    /// the caller's context; this establishes no new layout or input owner.
    pub fn paint_snapshot(
        cx: &mut PaintContext,
        rect: RectF,
        columns: usize,
        cells: &[StatusGridCell],
        wide_rows: &[StatusGridWideRow],
        metrics: &[StatusGridMetric],
    ) {
        Self::paint_snapshot_with_selection(
            cx,
            rect,
            columns,
            cells,
            wide_rows,
            metrics,
            StatusGridTonePresentation::default(),
            ReadoutTextOverflow::default(),
            None,
            None,
        );
    }

    fn paint_snapshot_with_selection(
        cx: &mut PaintContext,
        rect: RectF,
        columns: usize,
        cells: &[StatusGridCell],
        wide_rows: &[StatusGridWideRow],
        metrics: &[StatusGridMetric],
        tone_presentation: StatusGridTonePresentation,
        overflow: ReadoutTextOverflow,
        active_key: Option<u64>,
        selection: Option<&ReadOnlyTextSelection>,
    ) {
        let columns = columns.max(1);
        let typography = ReadoutTypography::for_theme(cx.text_engine, cx.theme);
        let colors = &cx.theme.colors;

        cx.scene.push_rect(rect, colors.surfaces.base0, 1, None);
        readout_border(cx, rect, colors.borders.subtle, 3);

        let pad = 8.0;
        let gap = 6.0;
        let cell_h = 34.0;
        let cell_w = ((rect.width - pad * 2.0 - gap * (columns.saturating_sub(1) as f32)) / columns as f32).max(80.0);

        for (index, cell_data) in cells.iter().enumerate() {
            let col = index % columns;
            let row = index / columns;
            let x = rect.x + pad + col as f32 * (cell_w + gap);
            let y = rect.y + pad + row as f32 * (cell_h + gap);
            let cell = RectF::new(x, y, cell_w, cell_h);

            cx.scene.push_rect(cell, colors.surfaces.level1, 2, None);
            readout_border(cx, cell, colors.borders.default, 4);
            register_status_grid_tooltip(cx, cell, cell_data.tooltip.as_ref());

            let label_key = status_grid_key(0, index);
            let label_selection = if active_key == Some(label_key) { selection } else { None };

            readout_text_region(
                cx,
                status_grid_cell_label_rect(cell, typography),
                &cell_data.label,
                typography.label_font(),
                colors.typography.secondary,
                overflow,
                label_selection,
            );

            let value_key = status_grid_key(1, index);
            let value_selection = if active_key == Some(value_key) { selection } else { None };

            paint_status_grid_value(
                cx,
                cell,
                RectF::new(cell.x + 7.0, cell.y + 15.0, cell.width - 14.0, 17.0),
                &cell_data.value,
                typography.value_font(cell_data.tone),
                overflow,
                cell_data.tone,
                tone_presentation,
                value_selection,
            );
        }

        let cell_rows = cells.len().div_ceil(columns);
        let mut y = rect.y + pad + cell_rows as f32 * cell_h + cell_rows.saturating_sub(1) as f32 * gap;

        for (row_index, row) in wide_rows.iter().enumerate() {
            y += gap;
            let row_rect = RectF::new(rect.x + pad, y, rect.width - pad * 2.0, 26.0);

            cx.scene.push_rect(row_rect, colors.surfaces.level1, 2, None);
            readout_border(cx, row_rect, colors.borders.default, 4);
            register_status_grid_tooltip(cx, row_rect, row.tooltip.as_ref());

            let label_key = status_grid_key(2, row_index);
            let label_selection = if active_key == Some(label_key) { selection } else { None };

            readout_text_region(
                cx,
                status_grid_wide_label_rect(row_rect, typography),
                &row.label,
                typography.label_font(),
                colors.typography.secondary,
                overflow,
                label_selection,
            );

            let value_key = status_grid_key(3, row_index);
            let value_selection = if active_key == Some(value_key) { selection } else { None };

            paint_status_grid_value(
                cx,
                row_rect,
                RectF::new(row_rect.x + 94.0, row_rect.y + 2.0, row_rect.width - 101.0, 22.0),
                &row.value,
                typography.value_font(row.tone),
                overflow,
                row.tone,
                tone_presentation,
                value_selection,
            );

            y = row_rect.bottom();
        }

        if !metrics.is_empty() {
            y += gap;
            let metric_rect = RectF::new(rect.x + pad, y, rect.width - pad * 2.0, 24.0);
            cx.scene.push_rect(metric_rect, colors.surfaces.level1, 2, None);
            readout_border(cx, metric_rect, colors.borders.default, 4);

            let metric_w = (metric_rect.width - 12.0) / metrics.len() as f32;

            for (index, metric) in metrics.iter().enumerate() {
                let x = metric_rect.x + 6.0 + index as f32 * metric_w;
                let item_rect = RectF::new(x, metric_rect.y, metric_w, metric_rect.height);
                register_status_grid_tooltip(cx, item_rect, metric.tooltip.as_ref());

                let label_key = status_grid_key(4, index);
                let label_selection = if active_key == Some(label_key) { selection } else { None };

                readout_text_region(
                    cx,
                    RectF::new(x, metric_rect.y + 3.0, metric_w * 0.58, 18.0),
                    &metric.label,
                    typography.label_font(),
                    colors.typography.secondary,
                    overflow,
                    label_selection,
                );

                let value_key = status_grid_key(5, index);
                let value_selection = if active_key == Some(value_key) { selection } else { None };

                paint_status_grid_value(
                    cx,
                    item_rect,
                    RectF::new(x + metric_w * 0.58, metric_rect.y + 3.0, metric_w * 0.38, 18.0),
                    &metric.value,
                    typography.value_font(metric.tone),
                    overflow,
                    metric.tone,
                    tone_presentation,
                    value_selection,
                );
            }
        }
    }

    fn text_region_at(&self, x: f32, y: f32) -> Option<ReadoutTextRegion> {
        self.text_region_matching(|_, rect| rect.contains_point(x, y))
    }

    fn text_region_by_key(&self, key: u64) -> Option<ReadoutTextRegion> {
        self.text_region_matching(|candidate, _| candidate == key)
    }

    fn refresh_active_selection_text(&mut self) {
        let Some(key) = self.active_selection_key else {
            return;
        };

        // Resolve the retained positional key against the current collection.
        if let Some(region) = self.text_region_by_key(key) {
            self.text_selection.set_text(region.text);
        } else {
            self.active_selection_key = None;
            self.text_selection.clear();
        }
    }

    fn clear_active_selection(&mut self) -> bool {
        if self.active_selection_key.is_none() && !self.text_selection.has_selection() && !self.text_selection.is_dragging() {
            return false;
        }

        self.active_selection_key = None;
        self.text_selection.clear();

        true
    }

    fn text_region_matching(&self, mut matches: impl FnMut(u64, RectF) -> bool) -> Option<ReadoutTextRegion> {
        status_grid_region_matching(
            self.layout_size,
            self.columns,
            &self.cells,
            &self.wide_rows,
            &self.metrics,
            self.tone_presentation,
            self.overflow,
            self.typography,
            &mut matches,
        )
    }
}

impl WidgetDowncast for StatusGrid {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for StatusGrid {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        self.typography = ReadoutTypography::for_theme(cx.text_engine, cx.theme);
        self.layout_size = Size::new(finite_readout_width(constraints, self.natural_width()), self.natural_height());

        LayoutResult::fit(self.layout_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.paint_readout(cx, rect);
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        let (hit_region, active_region) = match event {
            Event::Pointer(pe) => (self.text_region_at(pe.local_pos.0, pe.local_pos.1), self.active_selection_key.and_then(|key| self.text_region_by_key(key))),
            _ => (None, self.active_selection_key.and_then(|key| self.text_region_by_key(key))),
        };

        handle_readout_selection(self.selection_policy, &mut self.active_selection_key, &mut self.text_selection, hit_region, active_region, cx, event, phase)
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        selection_enabled(self.selection_policy)
    }

    fn focusable(&self) -> bool {
        selection_enabled(self.selection_policy)
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.clear_active_selection();
    }

    fn clear_read_only_text_selection(&mut self) -> bool {
        self.clear_active_selection()
    }

    fn debug_type_name(&self) -> &'static str {
        "StatusGrid"
    }
}

fn status_grid_region_matching(
    layout_size: Size,
    columns: usize,
    cells: &[StatusGridCell],
    wide_rows: &[StatusGridWideRow],
    metrics: &[StatusGridMetric],
    tone_presentation: StatusGridTonePresentation,
    overflow: ReadoutTextOverflow,
    typography: ReadoutTypography,
    matches: &mut impl FnMut(u64, RectF) -> bool,
) -> Option<ReadoutTextRegion> {
    let columns = columns.max(1);
    let rect = RectF::new(0.0, 0.0, layout_size.width, layout_size.height);
    let pad = 8.0;
    let gap = 6.0;
    let cell_h = 34.0;
    let cell_w = ((rect.width - pad * 2.0 - gap * (columns.saturating_sub(1) as f32)) / columns as f32).max(80.0);

    for (index, cell_data) in cells.iter().enumerate() {
        let col = index % columns;
        let row = index / columns;
        let x = rect.x + pad + col as f32 * (cell_w + gap);
        let y = rect.y + pad + row as f32 * (cell_h + gap);
        let cell = RectF::new(x, y, cell_w, cell_h);

        let label_rect = status_grid_cell_label_rect(cell, typography);
        let label_key = status_grid_key(0, index);

        if matches(label_key, label_rect) {
            return Some(ReadoutTextRegion::new(label_key, label_rect, cell_data.label.clone(), typography.label_font(), overflow));
        }

        let value_rect = status_grid_value_text_rect(RectF::new(cell.x + 7.0, cell.y + 15.0, cell.width - 14.0, 17.0), cell_data.tone, tone_presentation);
        let value_key = status_grid_key(1, index);

        if matches(value_key, value_rect) {
            return Some(ReadoutTextRegion::new(value_key, value_rect, cell_data.value.clone(), typography.value_font(cell_data.tone), overflow));
        }
    }

    let cell_rows = cells.len().div_ceil(columns);
    let mut y = rect.y + pad + cell_rows as f32 * cell_h + cell_rows.saturating_sub(1) as f32 * gap;
    for (row_index, row) in wide_rows.iter().enumerate() {
        y += gap;
        let row_rect = RectF::new(rect.x + pad, y, rect.width - pad * 2.0, 26.0);

        let label_rect = status_grid_wide_label_rect(row_rect, typography);
        let label_key = status_grid_key(2, row_index);

        if matches(label_key, label_rect) {
            return Some(ReadoutTextRegion::new(label_key, label_rect, row.label.clone(), typography.label_font(), overflow));
        }

        let value_rect =
            status_grid_value_text_rect(RectF::new(row_rect.x + 94.0, row_rect.y + 2.0, row_rect.width - 101.0, 22.0), row.tone, tone_presentation);
        let value_key = status_grid_key(3, row_index);

        if matches(value_key, value_rect) {
            return Some(ReadoutTextRegion::new(value_key, value_rect, row.value.clone(), typography.value_font(row.tone), overflow));
        }

        y = row_rect.bottom();
    }

    if !metrics.is_empty() {
        y += gap;
        let metric_rect = RectF::new(rect.x + pad, y, rect.width - pad * 2.0, 24.0);
        let metric_w = (metric_rect.width - 12.0) / metrics.len() as f32;

        for (index, metric) in metrics.iter().enumerate() {
            let x = metric_rect.x + 6.0 + index as f32 * metric_w;

            let label_rect = RectF::new(x, metric_rect.y + 3.0, metric_w * 0.58, 18.0);
            let label_key = status_grid_key(4, index);

            if matches(label_key, label_rect) {
                return Some(ReadoutTextRegion::new(label_key, label_rect, metric.label.clone(), typography.label_font(), overflow));
            }

            let value_rect =
                status_grid_value_text_rect(RectF::new(x + metric_w * 0.58, metric_rect.y + 3.0, metric_w * 0.38, 18.0), metric.tone, tone_presentation);
            let value_key = status_grid_key(5, index);

            if matches(value_key, value_rect) {
                return Some(ReadoutTextRegion::new(value_key, value_rect, metric.value.clone(), typography.value_font(metric.tone), overflow));
            }
        }
    }

    None
}

fn status_grid_height(columns: usize, cell_count: usize, wide_row_count: usize, has_metrics: bool) -> f32 {
    let columns = columns.max(1);
    let cell_rows = cell_count.div_ceil(columns);
    let pad_top = 8.0;
    let pad_bottom = 8.0;
    let gap = 6.0;
    let cell_h = 34.0;
    let mut height = pad_top + cell_rows as f32 * cell_h;

    if cell_rows > 1 {
        height += (cell_rows - 1) as f32 * gap;
    }

    height += wide_row_count as f32 * (gap + 26.0);

    if has_metrics {
        height += gap + 24.0;
    }

    height + pad_bottom
}

/// Owned label/value strings for one [`KeyValueStrip`] position.
#[derive(Clone, Debug)]
pub struct KeyValueItem {
    /// Owned descriptive caption.
    label: String,

    /// Owned displayed value, without parsing or binding.
    value: String,
}

impl KeyValueItem {
    /// Own both supplied strings without inferring state from their contents.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// Retained dense label/value strip with optional read-only text selection.
///
/// Defaults to two columns, Ellipsis and disabled selection. Data and identity
/// remain widget-owned; enabled selection uses existing focus/capture/clipboard
/// handling. HAL350's dense typography/selection geometry is not replaced by
/// the separately configurable compact appearance values.
pub struct KeyValueStrip {
    /// Retained identity allocated at construction.
    id: WidgetInternalId,

    /// Stored item-column count, clamped to at least one by configuration.
    columns: usize,

    /// Owned label/value items in display order.
    items: Vec<KeyValueItem>,

    /// Shared paint and selection text-fitting policy.
    overflow: ReadoutTextOverflow,

    /// Opt-in read-only selection policy.
    selection_policy: TextSelectionPolicy,

    /// Current positional region key within the owned items.
    active_selection_key: Option<u64>,

    /// Selection state belonging to this one retained strip.
    text_selection: ReadOnlyTextSelection,

    /// Last Layout allocation used for local selection hits.
    layout_size: Size,

    /// Layout-resolved dense typography matching the selection projection.
    typography: ReadoutTypography,
}

impl KeyValueStrip {
    /// Allocate a fresh identity and own the items with two columns, Ellipsis
    /// overflow and disabled read-only selection.
    pub fn new(items: Vec<KeyValueItem>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            columns: 2,
            items,
            overflow: ReadoutTextOverflow::default(),
            selection_policy: TextSelectionPolicy::Disabled,
            active_selection_key: None,
            text_selection: ReadOnlyTextSelection::disabled(),
            layout_size: Size::zero(),
            typography: ReadoutTypography::default(),
        }
    }

    /// Store at least one column without changing this widget's identity/items.
    pub fn with_columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

    /// Store the fitting/clipping policy while preserving identity and data.
    pub fn with_overflow(mut self, overflow: ReadoutTextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Set the existing read-only selection policy on this retained strip.
    /// Enabled selection uses ordinary focus, capture and clipboard handling.
    pub fn with_selection_policy(mut self, policy: TextSelectionPolicy) -> Self {
        self.selection_policy = policy;
        self.text_selection.set_policy(policy);
        self
    }

    /// Measure height from the current items, columns and fixed dense row recipe,
    /// independently of parent layout constraints.
    pub fn natural_height(&self) -> f32 {
        let rows = self.items.len().div_ceil(self.columns.max(1));
        10.0 + rows as f32 * 24.0
    }

    fn natural_width(&self) -> f32 {
        let columns = self.columns.max(1);
        16.0 + columns as f32 * 160.0 + 6.0 * columns.saturating_sub(1) as f32
    }

    /// Project owned data and current selection at `rect` through the caller's
    /// scene/text context, without creating another widget, layout or input owner.
    /// This does not retarget the stored Layout-based selection hit geometry.
    pub fn paint_strip(&self, cx: &mut PaintContext, rect: RectF) {
        let colors = &cx.theme.colors;
        let typography = ReadoutTypography::for_theme(cx.text_engine, cx.theme);

        cx.scene.push_rect(rect, colors.surfaces.base0, 1, None);
        readout_border(cx, rect, colors.borders.subtle, 3);

        let columns = self.columns.max(1);
        let item_w = (rect.width - 16.0 - 6.0 * columns.saturating_sub(1) as f32) / columns as f32;
        let item_h = 24.0;

        for (index, item) in self.items.iter().enumerate() {
            let col = index % columns;
            let row = index / columns;
            let x = rect.x + 8.0 + col as f32 * (item_w + 6.0);
            let y = rect.y + 6.0 + row as f32 * item_h;
            let label_key = key_value_strip_key(0, index);
            let label_selection = if self.active_selection_key == Some(label_key) { Some(&self.text_selection) } else { None };

            readout_text_region(
                cx,
                RectF::new(x, y, item_w * 0.34, 18.0),
                &item.label,
                typography.label_font(),
                colors.typography.secondary,
                self.overflow,
                label_selection,
            );

            let value_key = key_value_strip_key(1, index);
            let value_selection = if self.active_selection_key == Some(value_key) { Some(&self.text_selection) } else { None };

            readout_text_region(
                cx,
                RectF::new(x + item_w * 0.34, y, item_w * 0.62, 18.0),
                &item.value,
                typography.value_font(None),
                colors.typography.primary,
                self.overflow,
                value_selection,
            );
        }
    }

    fn text_region_at(&self, x: f32, y: f32) -> Option<ReadoutTextRegion> {
        self.text_region_matching(|_, rect| rect.contains_point(x, y))
    }

    fn text_region_by_key(&self, key: u64) -> Option<ReadoutTextRegion> {
        self.text_region_matching(|candidate, _| candidate == key)
    }

    fn text_region_matching(&self, mut matches: impl FnMut(u64, RectF) -> bool) -> Option<ReadoutTextRegion> {
        key_value_strip_region_matching(self.layout_size, self.columns, &self.items, self.overflow, self.typography, &mut matches)
    }

    fn clear_active_selection(&mut self) -> bool {
        if self.active_selection_key.is_none() && !self.text_selection.has_selection() && !self.text_selection.is_dragging() {
            return false;
        }

        self.active_selection_key = None;
        self.text_selection.clear();

        true
    }
}

fn key_value_strip_region_matching(
    layout_size: Size,
    columns: usize,
    items: &[KeyValueItem],
    overflow: ReadoutTextOverflow,
    typography: ReadoutTypography,
    matches: &mut impl FnMut(u64, RectF) -> bool,
) -> Option<ReadoutTextRegion> {
    let rect = RectF::new(0.0, 0.0, layout_size.width, layout_size.height);
    let columns = columns.max(1);
    let item_w = (rect.width - 16.0 - 6.0 * columns.saturating_sub(1) as f32) / columns as f32;
    let item_h = 24.0;

    for (index, item) in items.iter().enumerate() {
        let col = index % columns;
        let row = index / columns;
        let x = rect.x + 8.0 + col as f32 * (item_w + 6.0);
        let y = rect.y + 6.0 + row as f32 * item_h;

        let label_rect = RectF::new(x, y, item_w * 0.34, 18.0);
        let label_key = key_value_strip_key(0, index);

        if matches(label_key, label_rect) {
            return Some(ReadoutTextRegion::new(label_key, label_rect, item.label.clone(), typography.label_font(), overflow));
        }

        let value_rect = RectF::new(x + item_w * 0.34, y, item_w * 0.62, 18.0);
        let value_key = key_value_strip_key(1, index);

        if matches(value_key, value_rect) {
            return Some(ReadoutTextRegion::new(value_key, value_rect, item.value.clone(), typography.value_font(None), overflow));
        }
    }

    None
}

impl WidgetDowncast for KeyValueStrip {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for KeyValueStrip {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        self.typography = ReadoutTypography::for_theme(cx.text_engine, cx.theme);
        self.layout_size = Size::new(finite_readout_width(constraints, self.natural_width()), self.natural_height());

        LayoutResult::fit(self.layout_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.paint_strip(cx, rect);
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        let (hit_region, active_region) = match event {
            Event::Pointer(pe) => (self.text_region_at(pe.local_pos.0, pe.local_pos.1), self.active_selection_key.and_then(|key| self.text_region_by_key(key))),
            _ => (None, self.active_selection_key.and_then(|key| self.text_region_by_key(key))),
        };

        handle_readout_selection(self.selection_policy, &mut self.active_selection_key, &mut self.text_selection, hit_region, active_region, cx, event, phase)
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        selection_enabled(self.selection_policy)
    }

    fn focusable(&self) -> bool {
        selection_enabled(self.selection_policy)
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.clear_active_selection();
    }

    fn clear_read_only_text_selection(&mut self) -> bool {
        self.clear_active_selection()
    }

    fn debug_type_name(&self) -> &'static str {
        "KeyValueStrip"
    }
}
