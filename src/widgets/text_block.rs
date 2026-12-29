//! Wrapped and aligned read-only text with optional source-based selection.
//!
//! [`TextBlock`] retains the supplied source and caches logical paragraph lines
//! through the existing paragraph owner. Paint reshapes those face runs through
//! `TextEngine` and keeps their canonical line baselines. Selection delegates to
//! [`ReadOnlyTextSelection`]; soft wrapping adds no characters to copied source.
//!
//! Local cache changes and tree invalidation are distinct: builders do not
//! notify a tree, while [`TextBlock::set_text`] marks the caller-supplied node.

use crate::{
    core::{
        event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::Color,
        paragraph::{LayoutParams, LineWithSource, Paragraph, ParagraphLayoutEngine, Run, TextAlign, TextStyle},
        text_engine::{GlyphRun, TextBinding, TextEngine, TextInputError, UiText},
        text_selection::{ReadOnlyTextSelection, TextSelectionPolicy, hit_test_run, selection_spans},
        theme::Theme,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    platform::font_manager::FontFaceCatalog,
    utils::id::WidgetInternalId,
};
use std::borrow::Cow;

/// Framework-owned semantic color role for supporting form messages.
#[derive(Clone, Copy)]
pub(crate) enum FormFieldMessageRole {
    /// Resolve the message color from the theme's muted typography.
    Help,

    /// Resolve the message color from the theme's semantic error color.
    Error,
}

/// Uniform read-only text laid out as logical paragraph lines.
///
/// [`Self::new`] stores the source with size `18.0`, left alignment, wrapping,
/// theme-primary color and no selection. Size/color/alignment/wrap builders
/// store the supplied values without validation or tree notification; their
/// local cache effects are described on each method.
///
/// Paragraph layout retains original source positions and face runs. Paint
/// uses the existing text engine and line baselines; optional selection maps
/// those logical positions back to source bytes. Text replacement clears
/// selection/drag only when the bytes change.
///
/// [`Self::with_selection_policy`] and [`Self::set_selection_policy`] differ
/// for `Disabled`: the builder leaves an existing state alone, while the
/// setter removes it. Selection is read-only and uses the existing policy,
/// gesture and clipboard owners, not an editing engine.
pub struct TextBlock {
    /// Identity assigned when this TextBlock is constructed.
    id: WidgetInternalId,

    /// Original UTF-8 source used by paragraph ranges and selection.
    text: String,

    /// Raw logical font size supplied to the paragraph/text owners.
    font_size: f32,
    explicit_font_size: bool,

    /// Ordinary explicit color; absence uses the theme's primary typography.
    color: Option<Color>,

    /// Framework message role, whose semantic color takes precedence.
    form_message_role: Option<FormFieldMessageRole>,
    section_caption: Option<UiText>,

    /// Horizontal line placement used by paint and selection hit testing.
    align: TextAlign,

    /// Whether a finite offered width is used for line breaking.
    wrap: bool,

    /// Cached paragraph lines and their original source insertion positions.
    lines: Vec<LineWithSource>,

    /// Maximum-width offer used for the last local paragraph layout.
    cached_width: f32,

    /// Resolved logical paragraph extent before the separate constrained observation.
    cached_size: Size,

    /// Font catalog snapshot used by the cached paragraph runs.
    cached_catalog: Option<FontFaceCatalog>,

    /// Resolved primary text binding included in layout-cache eligibility.
    cached_primary: Option<TextBinding>,

    /// Canonical ascent/descent/gap/line-height bit patterns for that cache.
    cached_metrics: [u32; 4],

    /// Scale input last supplied to paragraph layout.
    cached_layout_scale: f32,

    /// Delegated source-based selection state, absent until explicitly configured.
    text_selection: Option<ReadOnlyTextSelection>,

    /// Last constrained size; hit testing uses its width for line alignment.
    layout_size: Option<Size>,
}

impl TextBlock {
    /// Store the source with size `18.0`, left alignment, wrapping and no selection.
    ///
    /// Ordinary color is resolved from the theme's primary typography. No
    /// source normalization, text layout or tree notification occurs here.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id:                  WidgetInternalId::new(),
            text:                text.into(),
            font_size:           18.0,
            explicit_font_size:  false,
            color:               None, // Default: use theme.colors.typography.primary
            form_message_role:   None,
            section_caption:    None,
            align:               TextAlign::Left,
            wrap:                true,
            lines:               Vec::new(),
            cached_width:        -1.0,
            cached_size:         Size::zero(),
            cached_catalog:      None,
            cached_primary:      None,
            cached_metrics:      [0; 4],
            cached_layout_scale: 1.0,
            text_selection:      None,
            layout_size:         None,
        }
    }

    /// Store a raw logical font size and clear the local paragraph cache.
    ///
    /// The value is not validated. No tree invalidation is requested.
    pub fn with_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self.explicit_font_size = true;
        self.invalidate_cache();
        self
    }

    /// Store an ordinary text color without clearing the cache or notifying a tree.
    ///
    /// A framework form-message role, when configured, resolves its semantic
    /// theme color ahead of this ordinary override.
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Store horizontal line alignment without clearing the cache or notifying a tree.
    ///
    /// Paint and selection hit testing read this placement choice.
    pub fn with_align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Store whether line breaking uses a finite offered width, clearing the local cache.
    ///
    /// Unbounded offers use the existing unbounded line-breaking width in
    /// either mode. This builder requests no tree invalidation.
    pub fn with_wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self.invalidate_cache();
        self
    }

    /// Select semantic message color, remove selection and store wrapping as enabled.
    ///
    /// This construction path does not clear the local paragraph cache.
    pub(crate) fn with_form_message_role(mut self, role: FormFieldMessageRole) -> Self {
        self.form_message_role = Some(role);
        self.text_selection = None;
        self.wrap = true;
        self
    }

    /// Resolve framework message roles before ordinary explicit/themed color.
    fn text_color(&self, theme: &Theme) -> Color {
        match self.form_message_role {
            Some(FormFieldMessageRole::Help) => theme.colors.typography.muted,
            Some(FormFieldMessageRole::Error) if theme.measured_desktop() => theme.desktop_error_ink(),
            Some(FormFieldMessageRole::Error) => theme.colors.semantic.error,
            None => self.color.unwrap_or(theme.colors.typography.primary),
        }
    }

    /// Replace the raw size and clear the cache only when its difference exceeds epsilon.
    pub(crate) fn set_font_size(&mut self, size: f32) {
        if !self.explicit_font_size || (self.font_size - size).abs() > f32::EPSILON {
            self.font_size = size;
            self.explicit_font_size = true;
            self.invalidate_cache();
        }
    }

    pub(crate) fn set_section_caption(&mut self, font: Option<UiText>) {
        if self.section_caption != font {
            self.section_caption = font;
            self.invalidate_cache();
        }
    }

    pub(crate) fn single_line_size(&self) -> Option<Size> {
        match self.lines.as_slice() {
            [entry] => Some(Size::new(entry.line.width, entry.line.height)),
            _ => None,
        }
    }

    /// Store the ordinary paint color without a tree notification.
    pub(crate) fn set_color(&mut self, color: Option<Color>) {
        self.color = color;
    }

    /// Replace the stored source, clear its local cache and mark the supplied node layout-dirty.
    ///
    /// This always replaces the String and clears paragraph layout, even for
    /// identical bytes. Changed bytes clear selection and end its drag;
    /// identical bytes preserve both.
    ///
    /// The caller must supply the correct node for this widget. This method
    /// does not validate that ownership relation or make replacement and tree
    /// invalidation an atomic owner transaction.
    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut LayoutContext, node_id: crate::core::widget_tree::NodeId) {
        self.replace_text(text.into());

        // The caller supplies the target node; this method does not validate its ownership.
        // SPEC-HAL-158 INV-DIRTY-1 (draft) marks tree layout dirty at the mounted setter.
        cx.tree.mark_layout_dirty(node_id);
    }

    /// Project changed source bytes for an owner that handles its own invalidation.
    ///
    /// Equal bytes leave cache and selection untouched. Returns whether the
    /// source changed; this helper does not notify the tree.
    pub(crate) fn project_text<'a>(&mut self, text: impl Into<Cow<'a, str>>) -> bool {
        let text = text.into();

        if self.text == text.as_ref() {
            return false;
        }

        self.replace_text(text.into_owned());

        true
    }

    /// Replace the source and clear the local cache even when its bytes are unchanged.
    ///
    /// Synchronize the delegated selection independently of that cache invalidation.
    fn replace_text(&mut self, text: String) {
        self.text = text;
        self.invalidate_cache();

        // SPEC-HAL-315 INV-315-4: Changed bytes retire selection/drag; identical source preserves them.
        if let Some(ref mut sel) = self.text_selection {
            sel.set_text(self.text.clone());
        }
    }

    /// Borrow the exact stored source, without soft-wrap characters or display reconstruction.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Clear local paragraph/layout observations without notifying a tree or clearing selection.
    fn invalidate_cache(&mut self) {
        self.cached_width = -1.0;
        self.lines.clear();
        self.cached_size = Size::zero();
        self.layout_size = None;
        self.cached_catalog = None;
        self.cached_primary = None;
    }

    /// Configure a fresh selection state for a non-Disabled policy.
    ///
    /// A non-Disabled policy replaces any existing selection/drag state using
    /// the current source. `Disabled` is a no-op on an already configured
    /// instance; use [`Self::set_selection_policy`] to remove that state.
    /// No tree invalidation is requested.
    pub fn with_selection_policy(mut self, policy: TextSelectionPolicy) -> Self {
        if policy != TextSelectionPolicy::Disabled {
            self.text_selection = Some(ReadOnlyTextSelection::new(policy, self.text.clone()));
        }
        self
    }

    /// Remove selection state for `Disabled`, or update/create it for another policy.
    ///
    /// Updating an existing non-Disabled state preserves its selection/drag;
    /// creating one starts from the current source. This setter requests no
    /// tree invalidation. It differs from [`Self::with_selection_policy`], whose
    /// `Disabled` case leaves existing state untouched.
    pub fn set_selection_policy(&mut self, policy: TextSelectionPolicy) {
        if policy == TextSelectionPolicy::Disabled {
            self.text_selection = None;
        } else {
            match &mut self.text_selection {
                Some(sel) => sel.set_policy(policy),
                None => {
                    self.text_selection = Some(ReadOnlyTextSelection::new(policy, self.text.clone()));
                }
            }
        }
    }

    fn is_selectable(&self) -> bool {
        self.text_selection.is_some()
    }

    #[cfg(all(test, not(target_arch = "wasm32"), not(target_os = "ios")))]
    pub(crate) fn test_selection_offsets(&self) -> Option<(usize, usize)> {
        let selection = self.text_selection.as_ref()?.selection();
        Some((selection.anchor, selection.head))
    }

    /// Reshape one cached run through the paragraph owner with its original source/catalog.
    fn shape_laid_out_run(&self, run: &Run, engine: &mut dyn TextEngine) -> Result<GlyphRun, TextInputError> {
        ParagraphLayoutEngine::shape_uniform_run(&self.text, run, self.cached_catalog.as_ref(), engine)
    }

    /// Map local coordinates into source bytes using cached line heights and face-run hits.
    ///
    /// Empty visual lines retain the paragraph-provided source insertion position.
    fn hit_test_position(&self, local_x: f32, local_y: f32, text_engine: &mut dyn crate::core::text_engine::TextEngine) -> usize {
        let mut cumulative_y = 0.0_f32;

        for (index, layout) in self.lines.iter().enumerate() {
            let line = &layout.line;
            cumulative_y += line.height;

            if local_y < cumulative_y || index + 1 == self.lines.len() {
                // This is the target line (or last line if Y is past all lines).
                let mut x = self.align.offset(line.width, self.layout_size.map_or(self.cached_size.width, |s| s.width));

                for (i, face_run) in line.runs.iter().enumerate() {
                    if local_x < x + face_run.width || i + 1 == line.runs.len() {
                        let run = self
                            .shape_laid_out_run(face_run, text_engine)
                            .expect("UI-TYPOGRAPHY-INPUT: TextBlock hit input failed");
                        return face_run.range.start + hit_test_run(&run, local_x - x);
                    }
                    x += face_run.width;
                }

                // An empty visual line keeps its paragraph-provided source insertion position.
                return layout.source_start;
            }
        }

        self.text.len()
    }
}

impl WidgetDowncast for TextBlock {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TextBlock {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let max_width = constraints.max_width;

        let desktop_message = self.form_message_role.is_some() && cx.theme.measured_desktop();
        let stock_size = desktop_message && !self.explicit_font_size;
        let font_size = if stock_size { 12.0 } else { self.font_size };
        let ui_font = self.section_caption.or_else(|| desktop_message.then(|| cx.theme.ui_body(font_size)));
        let catalog = cx.text_engine.font_face_catalog();
        let primary = catalog.as_ref().map(|catalog| {
            ui_font.and_then(|font| font.binding(catalog)).unwrap_or_else(|| {
                cx.text_engine
                    .resolve_text_style(&TextStyle::default().with_size(font_size))
                    .expect("UI-TYPOGRAPHY-INPUT: TextBlock primary face unavailable")
                    .binding
            })
        });

        let mut canonical_metrics = match ui_font {
            Some(font) => font.metrics(cx.text_engine),
            None => cx.text_engine.metrics("", font_size),
        };
        if stock_size {
            canonical_metrics.line_height = canonical_metrics.line_height.max(16.0);
        } else if self.section_caption.is_some() {
            canonical_metrics.line_height = canonical_metrics.line_height.max(14.0);
        }
        let metrics_key = [
            canonical_metrics.ascent.to_bits(),
            canonical_metrics.descent.to_bits(),
            canonical_metrics.line_gap.to_bits(),
            canonical_metrics.line_height.to_bits(),
        ];
        let same_catalog = match (&catalog, &self.cached_catalog) {
            (Some(a), Some(b)) => a.same_generation(b),
            (None, None) => true,
            _ => false,
        };
        // This implementation supplies logical scale 1.0 and includes it in the cache key.
        // Catalog, binding and metric observations also participate in local eligibility.
        let layout_scale = 1.0;

        // Rebuild for a changed width/catalog/binding/metric/scale input or absent lines.
        if self.cached_width != max_width
            || self.lines.is_empty()
            || !same_catalog
            || self.cached_primary != primary
            || self.cached_metrics != metrics_key
            || self.cached_layout_scale != layout_scale
        {
            // A nonpositive offered width publishes the existing empty layout result.
            if max_width <= 0.0 {
                self.lines.clear();
                self.cached_width = max_width;
                self.cached_size = Size::zero();
                self.layout_size = Some(Size::zero());

                return LayoutResult::new(Size::zero(), Size::zero());
            }

            // Determine effective width for line breaking.
            let effective_width = if self.wrap {
                if max_width.is_finite() {
                    max_width
                } else {
                    // An unbounded wrap request uses the no-wrap width sentinel.
                    f32::INFINITY
                }
            } else {
                f32::INFINITY
            };

            // L2.INV1: Supply canonical metrics with the existing width and logical scale.
            let params = LayoutParams {
                max_width: effective_width,
                scale: layout_scale,
                canonical_metrics,
            };

            // Build paragraph with uniform styling
            let color = self.text_color(cx.theme);
            let mut paragraph = Paragraph::from_plain_text(self.text.clone(), font_size, color);
            if self.section_caption.is_some() && let Some(binding) = &primary {
                paragraph.spans[0].style.cluster_gap = binding.cluster_gap();
            }

            // Prefer catalog layout, then the engine's shaper, retaining the existing fallback.
            self.lines = if let Some(catalog) = &catalog {
                ParagraphLayoutEngine::try_layout_catalog(&paragraph, catalog, Some(primary.as_ref().unwrap().face().font_id()), &params)
                    .expect("UI-TYPOGRAPHY-INPUT: TextBlock registered layout failed")
            } else if let Some(shaper) = cx.text_engine.shaper() {
                ParagraphLayoutEngine::try_layout_with_line_sources(&paragraph, shaper, &params).expect("UI-TYPOGRAPHY-INPUT: paragraph layout failed")
            } else {
                // An engine without a catalog or shaper retains the existing empty-line fallback.
                vec![LineWithSource::empty(canonical_metrics, 0)]
            };

            // Compute natural extent from paragraph line metrics. A finite
            // parent width is a fill-width allocation; an unbounded measurement
            // must report shaped text width, never the infinity sentinel.
            let natural_width = self.lines.iter().map(|entry| entry.line.width).fold(0.0, f32::max);
            let resolved_width = if max_width.is_finite() { max_width } else { natural_width };
            let total_height: f32 = self.lines.iter().map(|entry| entry.line.height).sum();

            self.cached_width = max_width;
            self.cached_size = Size::new(resolved_width, total_height);
            self.cached_catalog = catalog;
            self.cached_primary = primary;
            self.cached_metrics = metrics_key;
            self.cached_layout_scale = layout_scale;
        }

        // Cache constrained size; hit testing uses its width for horizontal line alignment.
        let constrained_h = self.cached_size.height.min(constraints.max_height);
        self.layout_size = Some(Size::new(self.cached_size.width.min(constraints.max_width), constrained_h));

        // Return the cached extent; the constrained size remains a separate observation.
        LayoutResult::fit(self.cached_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let container_width = rect.width;
        let color = self.text_color(cx.theme);
        let mut cumulative_y = 0.0_f32;

        // Selection range (if any).
        let sel_range = self
            .text_selection
            .as_ref()
            .and_then(|sel| if sel.has_selection() { Some(sel.range()) } else { None });
        let highlight_color = cx.theme.text_selection_color();

        let available_h = rect.height;

        for entry in &self.lines {
            let line = &entry.line;

            // Stop at the existing available-height cutoff; source bytes stay intact.
            if cumulative_y + line.height > available_h + 0.5 {
                break;
            }

            let x_offset = self.align.offset(line.width, container_width);
            let line_x = rect.x + x_offset;
            let line_y = rect.y + cumulative_y;

            let mut run_x = line_x;

            for face_run in &line.runs {
                let run = self
                    .shape_laid_out_run(face_run, cx.text_engine)
                    .expect("UI-TYPOGRAPHY-INPUT: TextBlock paint binding failed");

                // Line boxes stay canonical; actual face ascent aligns to their baseline.
                let run_y = line_y + line.baseline - run.ascent;
                let backgrounds = sel_range
                    .filter(|(start, end)| *end > face_run.range.start && *start < face_run.range.end)
                    .map(|(start, end)| {
                        selection_spans(
                            &run,
                            start.max(face_run.range.start) - face_run.range.start,
                            end.min(face_run.range.end) - face_run.range.start,
                            line.height,
                            run.ascent - line.baseline,
                            highlight_color,
                        )
                    })
                    .unwrap_or_default();

                if backgrounds.is_empty() {
                    cx.text_engine.draw(&run, run_x, run_y, color, crate::core::paint::LAYER_CONTENT, cx.scene);
                } else {
                    cx.text_engine
                        .draw_with_backgrounds(&run, run_x, run_y, color, backgrounds, crate::core::paint::LAYER_CONTENT, cx.scene);
                }

                run_x += face_run.width;
            }

            // Preserve layout's fractional line-height sum; Compile owns pixel snapping.
            cumulative_y += line.height;
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Input requires an installed delegated selection owner.
        if self.text_selection.is_none() {
            return false;
        }

        match event {
            // PointerDown delegates policy and click-count meaning to the selection owner.
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::Down
                    && pe.button == Some(PointerButton::Primary) =>
            {
                let click_count = cx.click_count();
                let in_capture = cx.has_pointer_capture();
                let shift = pe.modifiers.shift;
                let offset = self.hit_test_position(pe.local_pos.0, pe.local_pos.1, cx.text_engine());

                let sel = self.text_selection.as_mut().unwrap();
                if sel.pointer_down(offset, click_count, shift, in_capture, shift) {
                    cx.capture_pointer(PointerButton::Primary);
                    return true;
                }

                false
            }

            // DoubleClick retains the selection owner's existing gesture semantics.
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::DoubleClick
                    && pe.button == Some(PointerButton::Primary) =>
            {
                let in_capture = cx.has_pointer_capture();
                let offset = self.hit_test_position(pe.local_pos.0, pe.local_pos.1, cx.text_engine());

                let sel = self.text_selection.as_mut().unwrap();
                if sel.pointer_down(offset, 2, false, in_capture, false) {
                    return true;
                }

                false
            }

            // TripleClick retains the selection owner's existing click-count semantics.
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::TripleClick
                    && pe.button == Some(PointerButton::Primary) =>
            {
                let in_capture = cx.has_pointer_capture();
                let offset = self.hit_test_position(pe.local_pos.0, pe.local_pos.1, cx.text_engine());

                let sel = self.text_selection.as_mut().unwrap();
                if sel.pointer_down(offset, 3, false, in_capture, false) {
                    return true;
                }

                false
            }

            // PointerMove continues only an existing delegated drag.
            Event::Pointer(pe) if (phase == EventPhase::Target || phase == EventPhase::Bubble) && pe.kind == PointerEventKind::Move => {
                let is_dragging = self.text_selection.as_ref().map_or(false, |s| s.is_dragging());

                if !is_dragging {
                    return false;
                }

                let offset = self.hit_test_position(pe.local_pos.0, pe.local_pos.1, cx.text_engine());

                let sel = self.text_selection.as_mut().unwrap();
                sel.pointer_move(offset);
                true
            }

            // PointerUp completes an existing drag before releasing pointer ownership.
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::Up
                    && pe.button == Some(PointerButton::Primary) =>
            {
                let is_dragging = self.text_selection.as_ref().map_or(false, |s| s.is_dragging());

                if is_dragging {
                    let sel = self.text_selection.as_mut().unwrap();
                    sel.pointer_up();
                    cx.release_pointer();
                    return true;
                }

                false
            }

            // Target-phase Escape clears a nonempty delegated selection.
            Event::Key(ke) if phase == EventPhase::Target && ke.is_down && ke.key_code == KeyCode::Escape => {
                let sel = self.text_selection.as_mut().unwrap();
                if sel.has_selection() {
                    sel.clear();
                    return true;
                }

                false
            }

            // Platform copy/select-all chords retain the existing target-phase text route.
            Event::Text(te) if phase == EventPhase::Target => {
                #[cfg(target_os = "macos")]
                let shortcut_mod = te.modifiers.meta;
                #[cfg(not(target_os = "macos"))]
                let shortcut_mod = te.modifiers.ctrl;

                if !shortcut_mod {
                    return false;
                }

                let sel = self.text_selection.as_mut().unwrap();
                match te.text.as_str() {
                    "c" | "C" => {
                        if let Some(text) = sel.copy_to_clipboard() {
                            cx.clipboard_set_text(&text);
                            return true;
                        }
                        false
                    }
                    "a" | "A" => {
                        sel.select_all();
                        true
                    }
                    _ => false,
                }
            }

            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        self.is_selectable()
    }

    fn focusable(&self) -> bool {
        self.is_selectable()
    }

    fn capture_eligible(&self) -> bool {
        self.is_selectable()
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.clear_read_only_text_selection();
    }

    fn on_capture_leave(&mut self, _cx: &mut EventContext) {
        if let Some(ref mut sel) = self.text_selection {
            if sel.policy() == TextSelectionPolicy::OnCapture {
                sel.clear();
            }
        }
    }

    fn clear_read_only_text_selection(&mut self) -> bool {
        // No installed selection state gives this lifecycle hook nothing to retire.
        let Some(sel) = self.text_selection.as_mut() else {
            return false;
        };

        // Empty, inactive selection state is already clear.
        if !sel.has_selection() && !sel.is_dragging() {
            return false;
        }

        sel.clear();

        true
    }

    fn debug_type_name(&self) -> &'static str {
        "TextBlock"
    }
}

#[cfg(test)]
mod line_sequence_tests {
    use super::*;
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            icon::IconRegistry,
            scene::{SceneNode, TextNode},
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };

    const TEXT: &str = "The left half of the image is visible. Its right half is covered by an orange rectangle.";

    #[test]
    fn hal414_shared_text_replacement_preserves_existing_selection_policy() {
        let mut block = TextBlock::new("Source λ").with_selection_policy(TextSelectionPolicy::Enabled);
        block.text_selection.as_mut().unwrap().select_all();
        let buffer = block.text.as_ptr();
        assert!(!block.project_text("Source λ"));
        assert_eq!(block.text.as_ptr(), buffer);
        assert!(block.text_selection.as_ref().unwrap().has_selection());
        assert!(block.project_text(String::from("Changed λ")));
        assert!(!block.text_selection.as_ref().unwrap().has_selection());
        block.text_selection.as_mut().unwrap().select_all();
        block.replace_text("Changed λ".into());
        assert!(block.text_selection.as_ref().unwrap().has_selection(), "the shared legacy replacement keeps equal-source selection semantics");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn registered_textblock_clusters_wrap_hit_copy_and_catalog_identity() {
        use crate::platform::font_manager::FontManager;
        let mut engine = FontManagerTextEngine::new();
        let primary = engine.shape("Latin", 18.0).binding.unwrap();
        let mut fonts = FontManager::new();
        let primary_id = fonts
            .load_font_memory(primary.face().data().clone(), Some(primary.face().family_name().to_owned()))
            .unwrap();
        let fallback = fonts.load_font_file("/System/Library/Fonts/Supplemental/Arial Unicode.ttf").unwrap();
        let catalog = fonts.face_catalog();
        assert!(catalog.same_generation(&catalog.clone()));
        assert!(!catalog.same_generation(&fonts.face_catalog()));
        let face = fonts.get_face(fallback).unwrap();
        for ch in ['\u{770b}', '龍', '한'] {
            let actual = ttf_parser::Face::parse(&face.data, 0).unwrap().glyph_index(ch).is_some_and(|id| id.0 != 0);
            assert_eq!(face.coverage_map.covers(ch), actual);
        }
        let mut engine = FontManagerTextEngine::with_face_catalog(catalog.clone(), primary_id).unwrap();
        let mut crossed_fallback_boundary = false;
        for text in ["Latin Привет 看 龍 한글\nSecond ffi e\u{301}", "אבג 看龍 דהו", "a\n\n看\n"] {
            let mut block = TextBlock::new(text).with_size(18.0).with_selection_policy(TextSelectionPolicy::Enabled);
            let paragraph = Paragraph::new(text, TextStyle::default().with_size(18.0));
            block.lines = ParagraphLayoutEngine::try_layout_catalog(
                &paragraph,
                &catalog,
                Some(primary_id),
                &LayoutParams {
                    max_width: 110.0,
                    ..Default::default()
                },
            )
            .unwrap();
            block.cached_catalog = Some(catalog.clone());
            block.cached_size = Size::new(110.0, 500.0);
            let mut ranges = Vec::new();
            let mut line_y = 0.0f32;
            for entry in &block.lines {
                let line = &entry.line;
                let mut x = 0.0;
                for (index, run) in line.runs.iter().enumerate() {
                    if index > 0 && text.starts_with("Latin") {
                        let previous = &line.runs[index - 1];
                        if previous.font_id != run.font_id {
                            assert_eq!(previous.range.end, run.range.start);
                            for side in [-0.01, 0.01] {
                                assert_eq!(block.hit_test_position(x + side, line_y + line.height * 0.5, &mut engine), run.range.start);
                            }
                            crossed_fallback_boundary = true;
                        }
                    }
                    ranges.push(run.range.clone());
                    let shaped = block.shape_laid_out_run(run, &mut engine).unwrap();
                    assert_eq!(shaped.text, text[run.range.clone()]);
                    assert_eq!(shaped.binding.as_ref().unwrap().face().font_id(), run.font_id);
                    assert!((shaped.width - run.width).abs() < 0.001);
                    assert!(shaped.glyphs.iter().all(|glyph| glyph.id != 0));
                    if text.starts_with("אבג") {
                        assert!(
                            shaped
                                .clusters
                                .iter()
                                .all(|cluster| cluster.direction == crate::core::text_shaper::TextDirection::RightToLeft),
                            "fallback must preserve the primary styled span direction"
                        );
                    }
                    for cluster in &shaped.clusters {
                        let offset = run.range.start + hit_test_run(&shaped, (cluster.x_start + cluster.x_end) * 0.5);
                        assert!(text.is_char_boundary(offset));
                        assert!(offset == run.range.start + cluster.source.start || offset == run.range.start + cluster.source.end);
                        assert_eq!(block.hit_test_position(x + (cluster.x_start + cluster.x_end) * 0.5, line_y + line.height * 0.5, &mut engine), offset);
                    }
                    if text[run.range.clone()].chars().all(|ch| ch.is_ascii() && !ch.is_control()) {
                        assert_eq!(run.font_id, primary_id);
                    }
                    x += run.width;
                }
                assert!((x - line.width).abs() < 0.001);
                line_y += line.height;
            }
            ranges.sort_by_key(|range| range.start);
            let covered: String = ranges.iter().map(|range| &text[range.clone()]).collect();
            assert_eq!(covered, text.replace('\n', ""));
            let selection = block.text_selection.as_mut().unwrap();
            selection.select_all();
            assert_eq!(selection.copy_to_clipboard().as_deref(), Some(text));
        }
        assert!(crossed_fallback_boundary);
        let unsupported = Paragraph::new("a\u{10ffff}b", TextStyle::default());
        let collapsed = ParagraphLayoutEngine::try_layout_with_catalog(
            &unsupported,
            &catalog,
            primary_id,
            &LayoutParams {
                max_width: 0.0,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            collapsed
                .iter()
                .flat_map(|line| &line.runs)
                .map(|run| &unsupported.text[run.range.clone()])
                .collect::<String>(),
            unsupported.text
        );
        let mut invalid = Paragraph::new("看", TextStyle::default());
        invalid.spans[0].range.start = 1;
        assert!(matches!(
            ParagraphLayoutEngine::try_layout_with_catalog(&invalid, &catalog, primary_id, &Default::default()),
            Err(TextInputError::PositionOverflow)
        ));
        let lines = ParagraphLayoutEngine::try_layout_with_catalog(&unsupported, &catalog, primary_id, &Default::default()).unwrap();
        assert_eq!(
            lines
                .iter()
                .flat_map(|line| &line.runs)
                .map(|run| &unsupported.text[run.range.clone()])
                .collect::<String>(),
            unsupported.text
        );
        assert!(
            lines
                .iter()
                .flat_map(|line| &line.runs)
                .flat_map(|run| &run.glyphs)
                .any(|glyph| glyph.glyph_id == 0)
        );
        assert!(matches!(
            ParagraphLayoutEngine::try_layout_with_catalog(&unsupported, &catalog, u64::MAX, &Default::default()),
            Err(TextInputError::FontUnavailable)
        ));
    }

    fn collect_text<'a>(nodes: &'a [SceneNode], texts: &mut Vec<&'a TextNode>) {
        for node in nodes {
            match node {
                SceneNode::Text(text) => texts.push(text),
                SceneNode::RetainedFragment(fragment) => collect_text(&fragment.children, texts),
                SceneNode::Clip(clip) => collect_text(&clip.children, texts),
                SceneNode::Layer(layer) => collect_text(&layer.children, texts),
                SceneNode::Scroll(scroll) => collect_text(&scroll.children, texts),
                _ => {}
            }
        }
    }

    fn measure_block(block: &mut TextBlock, engine: &mut FontManagerTextEngine, width: f32) -> Size {
        let mut tree = WidgetTree::new();
        let theme = Theme::dark();
        let _layout = crate::core::rect_authority::LayoutAuthorityGuard::enter();
        block
            .layout(&mut LayoutContext::new(&mut tree, engine, &theme), Constraints::new(0.0, width, 0.0, f32::INFINITY), &[])
            .size
    }

    #[test]
    fn textblock_hardbreak_selection_maps_actual_source() {
        let mut engine = FontManagerTextEngine::new();
        let text = "alpha\n\nβeta\nγ";
        let mut block = TextBlock::new(text).with_size(13.0).with_selection_policy(TextSelectionPolicy::Enabled);

        for width in [120.0, 24.0] {
            measure_block(&mut block, &mut engine, width);
            assert_eq!(block.lines.len() > 4, width == 24.0);
            let blank = block.lines.iter().position(|line| line.line.runs.is_empty()).unwrap();
            let blank_y = block.lines[..blank].iter().map(|line| line.line.height).sum::<f32>() + block.lines[blank].line.height * 0.5;
            let insertion = block.hit_test_position(7.0, blank_y, &mut engine);
            assert_eq!(insertion, "alpha\n".len());
            let end = block.hit_test_position(100.0, f32::INFINITY, &mut engine);
            let selection = block.text_selection.as_mut().unwrap();
            assert!(selection.pointer_down(insertion, 1, false, false, false));
            selection.pointer_move(end);
            selection.pointer_up();
            assert_eq!(selection.selected_text(), "\nβeta\nγ");
        }

        let mut edge_lines = TextBlock::new("\nβ\n\nγ\n");
        measure_block(&mut edge_lines, &mut engine, 120.0);
        let mut y = 0.0;
        let mut insertions = Vec::new();
        for entry in &edge_lines.lines {
            if entry.line.runs.is_empty() {
                insertions.push(edge_lines.hit_test_position(15.0, y + entry.line.height * 0.5, &mut engine));
            }
            y += entry.line.height;
        }
        assert_eq!(insertions, [0, "\nβ\n".len(), edge_lines.text().len()]);
    }

    fn paint_block(block: &TextBlock, engine: &mut FontManagerTextEngine, rect: RectF, scale: f32) -> Vec<TextNode> {
        use crate::core::{
            animation::Timeline, event::KeyboardAuthorityMode, layout_transition::InterpolatedVisualRects, rect_authority::PaintAuthorityGuard,
            scene::SceneBuilder,
        };

        let tree = WidgetTree::new();
        let theme = Theme::dark();
        let icons = IconRegistry::new(&[]);
        let timeline = Timeline::default();
        let transitions = InterpolatedVisualRects::default();
        let mut scene = SceneBuilder::with_scale_factor(scale);
        let mut overlays = Vec::new();
        let mut tooltips = Vec::new();
        {
            let _paint = PaintAuthorityGuard::enter();
            block.paint(
                &mut PaintContext::new(
                    &tree,
                    &mut scene,
                    &theme,
                    engine,
                    &icons,
                    0,
                    &timeline,
                    &transitions,
                    &mut overlays,
                    &mut tooltips,
                    scale,
                    None,
                    KeyboardAuthorityMode::Navigation,
                ),
                rect,
                &[],
            );
        }
        scene
            .build()
            .root
            .into_iter()
            .filter_map(|node| match node {
                SceneNode::Text(text) => Some(text),
                _ => None,
            })
            .collect()
    }

    const FRACTIONAL_TEXT: &str = "Дробные метрики сохраняют каждую строку текста при переносе.";

    #[test]
    fn text_selection_palette_text_block_paints_selected_characters() {
        use crate::tests::_support::{assert_painted_text_backgrounds, text_selection_palette_cases};

        for (theme, expected) in text_selection_palette_cases() {
            let mut block = TextBlock::new("selected block").with_selection_policy(TextSelectionPolicy::Enabled);
            block.text_selection.as_mut().unwrap().select_all();
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(block), None, 0);
            let frame = RetainedSceneTestHarness::new().frame(
                &mut tree,
                root,
                Constraints::loose(Size::new(300.0, 100.0)),
                &theme,
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
            );
            assert_painted_text_backgrounds(&frame.scene_root, "selected block", &[expected]);
        }
    }

    #[test]
    fn fractional_wrapped_lines_paint_at_exact_measured_height() {
        for scale in [1.0, 1.5, 2.0] {
            let mut engine = FontManagerTextEngine::new();
            engine.set_scale(scale);
            let mut block = TextBlock::new(FRACTIONAL_TEXT).with_size(22.0);
            let measured = measure_block(&mut block, &mut engine, 180.0);
            assert!(block.lines.len() >= 3);
            assert!(block.lines.iter().all(|entry| entry.line.height.fract() > 0.5));
            assert_eq!(measured.height, block.lines.iter().map(|entry| entry.line.height).sum::<f32>());
            let rect = RectF::new(7.25, 3.5, measured.width, measured.height);
            let texts = paint_block(&block, &mut engine, rect, scale);
            assert_eq!(
                texts.iter().map(|node| node.text.as_str()).collect::<String>(),
                FRACTIONAL_TEXT,
                "every measured line must reach Scene at scale {scale}"
            );
            let mut nodes = texts.iter();
            let mut line_top = 0.0;
            for entry in &block.lines {
                let line = &entry.line;
                let mut run_x = rect.x;
                for face_run in &line.runs {
                    let node = nodes.next().expect("measured run must be painted");
                    let shaped = block.shape_laid_out_run(face_run, &mut engine).unwrap();
                    assert!(shaped.glyphs.iter().all(|glyph| glyph.id != 0));
                    assert_eq!(node.text, FRACTIONAL_TEXT[face_run.range.clone()]);
                    assert_eq!(node.binding, shaped.binding);
                    assert_eq!(node.position.x, run_x);
                    assert_eq!(node.position.y, rect.y + line_top + line.baseline - shaped.ascent);
                    assert!(node.backgrounds.is_empty());
                    run_x += face_run.width;
                }
                line_top += line.height;
            }
            assert!(nodes.next().is_none());
        }
    }

    #[test]
    fn fractional_wrapped_lines_preserve_constrained_height_truncation() {
        let mut engine = FontManagerTextEngine::new();
        let mut block = TextBlock::new(FRACTIONAL_TEXT).with_size(22.0);
        let measured = measure_block(&mut block, &mut engine, 180.0);
        assert!(block.lines.len() >= 3);
        let first_two: f32 = block.lines[..2].iter().map(|entry| entry.line.height).sum();
        for (height, count) in [
            (0.0, 0),
            (block.lines[0].line.height - 1.0, 0),
            (first_two, 2),
            (measured.height - 1.0, block.lines.len() - 1),
        ] {
            let expected = block.lines[..count]
                .iter()
                .flat_map(|entry| &entry.line.runs)
                .map(|run| &FRACTIONAL_TEXT[run.range.clone()])
                .collect::<String>();
            let texts = paint_block(&block, &mut engine, RectF::new(0.0, 0.0, measured.width, height), 1.0);
            assert_eq!(texts.iter().map(|node| node.text.as_str()).collect::<String>(), expected, "only complete lines may paint at height {height}");
        }
    }

    #[test]
    fn fractional_line_hits_and_selection_backgrounds_use_measured_boundaries() {
        let mut engine = FontManagerTextEngine::new();
        let mut block = TextBlock::new(FRACTIONAL_TEXT)
            .with_size(22.0)
            .with_align(TextAlign::Center)
            .with_selection_policy(TextSelectionPolicy::Enabled);
        let measured = measure_block(&mut block, &mut engine, 180.0);
        block.text_selection.as_mut().unwrap().select_all();
        let mut boundary = 0.0;
        for pair in block.lines.windows(2) {
            boundary += pair[0].line.height;
            let next_line_x = block.align.offset(pair[1].line.width, measured.width);
            assert_eq!(
                block.hit_test_position(next_line_x, boundary, &mut engine),
                pair[1].line.runs[0].range.start,
                "hit at a measured line boundary must enter the next line"
            );
        }
        let rect = RectF::new(7.25, 3.5, measured.width, measured.height);
        let texts = paint_block(&block, &mut engine, rect, 1.0);
        let mut nodes = texts.iter();
        let mut line_top = 0.0;
        for entry in &block.lines {
            let line = &entry.line;
            let mut run_x = rect.x + block.align.offset(line.width, rect.width);
            for run in &line.runs {
                let node = nodes.next().expect("selected line must be painted");
                assert_eq!(node.text, FRACTIONAL_TEXT[run.range.clone()]);
                assert_eq!(node.position.x, run_x);
                assert!(!node.backgrounds.is_empty());
                for background in &node.backgrounds {
                    assert_eq!(node.position.y + background.y_offset, rect.y + line_top);
                    assert_eq!(background.height, line.height);
                    assert_eq!(background.color.a, Theme::dark().typography.selection_alpha);
                }
                run_x += run.width;
            }
            line_top += line.height;
        }
        assert!(nodes.next().is_none());
        assert_eq!(block.text_selection.as_ref().unwrap().copy_to_clipboard().as_deref(), Some(FRACTIONAL_TEXT));
    }

    #[test]
    fn fractional_text_keeps_natural_width_and_finite_wrap_allocation() {
        let mut engine = FontManagerTextEngine::new();
        let mut block = TextBlock::new(FRACTIONAL_TEXT).with_size(22.0);
        let natural = measure_block(&mut block, &mut engine, f32::INFINITY);
        assert_eq!(block.lines.len(), 1);
        assert_eq!(natural.width, block.lines[0].line.width);
        assert_eq!(natural.height, block.lines[0].line.height);
        let wrapped = measure_block(&mut block, &mut engine, 180.0);
        assert_eq!(wrapped.width, 180.0);
        assert!(wrapped.height > natural.height);
        block = block.with_wrap(false);
        let unwrapped = measure_block(&mut block, &mut engine, 180.0);
        assert_eq!(unwrapped.width, 180.0);
        assert_eq!(unwrapped.height, natural.height);
        assert_eq!(block.lines.len(), 1);
        let texts = paint_block(&block, &mut engine, RectF::new(0.0, 0.0, unwrapped.width, unwrapped.height), 1.0);
        assert_eq!(texts.len(), 1);
        assert_eq!(texts[0].text, FRACTIONAL_TEXT);
    }

    #[test]
    fn paragraph_line_order_reaches_text_block_paint_in_source_order() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(TextBlock::new(TEXT).with_size(23.0)), None, 0);
        let mut text_engine = FontManagerTextEngine::new();
        let mut harness = RetainedSceneTestHarness::new();
        let frame = harness.frame(
            &mut tree,
            root,
            Constraints {
                min_width:  371.0,
                max_width:  371.0,
                min_height: 0.0,
                max_height: 200.0,
            },
            &Theme::dark(),
            &mut text_engine,
            &IconRegistry::new(&[]),
        );

        let mut texts = Vec::new();
        collect_text(&frame.scene_root, &mut texts);
        let painted_lines: Vec<_> = texts.iter().map(|text| text.text.as_str()).collect();

        assert!(painted_lines.len() >= 3);
        assert_eq!(painted_lines.concat(), TEXT);
        assert!(texts.windows(2).all(|pair| { pair[0].position.y < pair[1].position.y }));
    }
}
