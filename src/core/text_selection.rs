// SPEC-HAL-315: Read-Only Text Selection Subsystem
//
// Composable, policy-governed, read-only text selection for non-editable
// text regions. Widgets opt in by embedding ReadOnlyTextSelection and
// forwarding pointer events.
//
// Hit-test and rendering functions are free functions operating on
// GlyphRun data — they do NOT extend the TextEngine trait.
//
// INV-315-1: anchor/head always valid byte offsets within text.
// INV-315-2: Selection state never modified during layout/paint.
// INV-315-5: No persistent references to GlyphRun or TextEngine.
// FORBID-315-1: No text mutation.
// FORBID-315-2: No cursor rendering.

use crate::core::{
    editing::Selection,
    paint::{Color, TextBackgroundSpan},
    text_engine::GlyphRun,
};

/// Controls which forwarded pointer-down gestures can begin a selection.
///
/// The caller handles routing and supplies the capture and modifier flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextSelectionPolicy {
    /// Refuses new selection gestures. This is the default policy.
    Disabled,

    /// Admits forwarded gestures regardless of the supplied flags.
    Enabled,

    /// Admits a gesture when the caller supplies `in_capture` as `true`.
    OnCapture,

    /// Admits a gesture when the caller supplies `modifier_held` as `true`.
    OnModifier,
}

impl Default for TextSelectionPolicy {
    fn default() -> Self {
        Self::Disabled
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionDrag {
    Idle,
    Character,
    // Preserve the original word when dragging in either direction.
    Word { anchor_start: usize, anchor_end: usize },
    // Pointer motion keeps the range of a select-all gesture.
    Line,
}

/// Read-only selection over one source string supplied by its widget.
///
/// SPEC-HAL-315 §4.2. Owns the string and reuses [`Selection`] for anchor/head
/// positions measured in UTF-8 bytes. The widget supplies source updates through
/// [`Self::set_text`]. Positions stay on UTF-8 scalar boundaries
/// (SPEC-HAL-315 INV-315-1).
///
/// [`Self::selected_text`] borrows a substring of that string.
/// [`Self::copy_to_clipboard`] returns an owned copy for the caller to write
/// to the clipboard.
pub struct ReadOnlyTextSelection {
    selection: Selection,
    text:      String,
    policy:    TextSelectionPolicy,
    drag:      SelectionDrag,
}

impl ReadOnlyTextSelection {
    /// Create with the given policy and initial text.
    pub fn new(policy: TextSelectionPolicy, text: String) -> Self {
        Self {
            selection: Selection::new(),
            text,
            policy,
            drag: SelectionDrag::Idle,
        }
    }

    /// Create with Disabled policy and empty text.
    pub fn disabled() -> Self {
        Self::new(TextSelectionPolicy::Disabled, String::new())
    }

    /// Takes ownership of a supplied source string.
    ///
    /// Identical bytes keep the stored string, selection range and ongoing drag.
    /// Changed bytes replace the stored string, collapse the range to `(0, 0)`
    /// and end the drag. The comparison uses byte equality without normalization.
    ///
    /// # Examples
    ///
    /// This gesture selects `β` from the original string. The widget can refresh
    /// its source before the pointer is released.
    ///
    /// ```rust
    /// use halcyon::core::text_selection::{ReadOnlyTextSelection, TextSelectionPolicy};
    ///
    /// let mut selection = ReadOnlyTextSelection::new(TextSelectionPolicy::Enabled, "aβ".into());
    /// assert!(selection.pointer_down(1, 1, false, false, false));
    /// selection.pointer_move("aβ".len());
    ///
    /// selection.set_text("aβ".into());
    /// assert_eq!(selection.selected_text(), "β");
    /// assert!(selection.is_dragging());
    ///
    /// selection.set_text("x".into());
    /// assert_eq!(selection.range(), (0, 0));
    /// assert!(!selection.is_dragging());
    /// ```
    pub fn set_text(&mut self, text: String) {
        // SPEC-HAL-315 INV-315-4: An equal source refresh must keep an in-progress drag.
        if self.text != text {
            self.text = text;
            self.clear();
        }
    }

    /// Set policy. Clears selection if new policy is Disabled.
    pub fn set_policy(&mut self, policy: TextSelectionPolicy) {
        self.policy = policy;
        if policy == TextSelectionPolicy::Disabled {
            self.clear();
        }
    }

    /// Current policy.
    pub fn policy(&self) -> TextSelectionPolicy {
        self.policy
    }

    // Pointer gestures forwarded by the widget.

    /// Starts a selection gesture and returns whether the policy admitted it.
    ///
    /// Rounds `byte_offset` down to a UTF-8 scalar boundary within the stored
    /// text. One click collapses the selection there, or extends from the
    /// current anchor when `shift` is true. Two clicks select the range from
    /// [`find_word_boundaries`]. Other click counts select all text.
    ///
    /// `in_capture` and `modifier_held` are caller-supplied policy inputs.
    /// A refused gesture leaves the selection and drag unchanged.
    pub fn pointer_down(&mut self, byte_offset: usize, click_count: u32, shift: bool, in_capture: bool, modifier_held: bool) -> bool {
        if !self.is_allowed(in_capture, modifier_held) {
            return false;
        }

        // SPEC-HAL-315 INV-315-1: Keep the byte position safe for slicing the stored text.
        let offset = self.text.floor_char_boundary(byte_offset);

        match click_count {
            1 => {
                if shift {
                    self.selection.extend_to(offset);
                } else {
                    self.selection.clear(offset);
                }
                self.drag = SelectionDrag::Character;
            }
            2 => {
                let (ws, we) = find_word_boundaries(&self.text, offset);
                self.selection.anchor = ws;
                self.selection.head = we;
                self.drag = SelectionDrag::Word {
                    anchor_start: ws,
                    anchor_end:   we,
                };
            }
            _ => {
                self.selection.anchor = 0;
                self.selection.head = self.text.len();
                self.drag = SelectionDrag::Line;
            }
        }

        true
    }

    /// Updates the active drag using the offered byte offset rounded down
    /// to a UTF-8 scalar boundary in the stored text.
    ///
    /// A character drag moves the head and keeps the anchor. A word drag
    /// includes the original word and extends by whole class runs.
    /// Idle and select-all states leave the range unchanged. The policy
    /// is checked when the gesture starts.
    pub fn pointer_move(&mut self, byte_offset: usize) {
        // SPEC-HAL-315 INV-315-1: Normalize the drag head before it can become a slice boundary.
        let offset = self.text.floor_char_boundary(byte_offset);

        match self.drag {
            SelectionDrag::Idle => {}
            SelectionDrag::Character => {
                self.selection.extend_to(offset);
            }
            SelectionDrag::Word { anchor_start, anchor_end } => {
                let (ws, we) = find_word_boundaries(&self.text, offset);
                // Keep the original word by anchoring at its far edge.
                if offset < anchor_start {
                    self.selection.anchor = anchor_end;
                    self.selection.head = ws;
                } else {
                    self.selection.anchor = anchor_start;
                    self.selection.head = we;
                }
            }
            SelectionDrag::Line => {
                // Keep the existing select-all range.
            }
        }
    }

    /// Pointer up. Finalizes drag.
    pub fn pointer_up(&mut self) {
        self.drag = SelectionDrag::Idle;
    }

    /// Whether a drag is in progress.
    pub fn is_dragging(&self) -> bool {
        self.drag != SelectionDrag::Idle
    }

    /// Selects all stored text, from byte zero to the text length.
    ///
    /// Applies in any policy and keeps the current drag state.
    pub fn select_all(&mut self) {
        self.selection.anchor = 0;
        self.selection.head = self.text.len();
    }

    /// Collapses the selection at byte zero and ends the drag.
    pub fn clear(&mut self) {
        self.selection.clear(0);
        self.drag = SelectionDrag::Idle;
    }

    /// HAL390 §16: the deferred owner restores an exact logical interval,
    /// without gestures, clamping, geometry or capture authority.
    pub(crate) fn restore_markdown_read_handoff(&mut self, text: &str, anchor: usize, head: usize) -> bool {
        if self.text != text || !text.is_char_boundary(anchor) || !text.is_char_boundary(head) {
            return false;
        }
        self.selection.anchor = anchor;
        self.selection.head = head;
        self.drag = SelectionDrag::Idle;
        true
    }

    // Selection queries.

    /// Whether there is a non-empty selection.
    pub fn has_selection(&self) -> bool {
        !self.selection.is_empty()
    }

    /// Get the selected text substring.
    /// Returns empty string if no selection.
    pub fn selected_text(&self) -> &str {
        &self.text[self.selection.start()..self.selection.end()]
    }

    /// Get the selection range (start, end) in byte offsets.
    /// A collapsed range gives the current insertion position.
    pub fn range(&self) -> (usize, usize) {
        (self.selection.start(), self.selection.end())
    }

    /// Borrows the logical selection with its anchor and head byte offsets.
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// Get the stored text reference.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns an owned copy of the selected text, or `None` for an empty selection.
    ///
    /// The caller owns any clipboard write.
    pub fn copy_to_clipboard(&self) -> Option<String> {
        if self.selection.is_empty() { None } else { Some(self.selected_text().to_string()) }
    }

    // Interpret the caller's flags at pointer-down admission.
    fn is_allowed(&self, in_capture: bool, modifier_held: bool) -> bool {
        match self.policy {
            TextSelectionPolicy::Disabled => false,
            TextSelectionPolicy::Enabled => true,
            TextSelectionPolicy::OnCapture => in_capture,
            TextSelectionPolicy::OnModifier => modifier_held,
        }
    }
}

// Run-local geometry.

/// Maps a run-local x coordinate to a source byte offset.
///
/// In the first matching cluster interval, a hit before the midpoint
/// uses the left edge and a hit at or after it uses the right edge.
/// Left-to-right clusters map left to source start and right to source
/// end. Right-to-left clusters reverse that mapping. Outside the intervals,
/// the nearest edge wins, with ties going to the last edge visited.
///
/// For runs without clusters, uses glyph midpoints and scalar-start byte
/// offsets. If no midpoint qualifies or its corresponding offset is
/// unavailable, returns the source text length.
pub fn hit_test_run(run: &GlyphRun, target_x: f32) -> usize {
    // Resolve visual cluster edges to logical byte offsets first.
    if !run.clusters.is_empty() {
        let mut best = (f32::INFINITY, 0);
        for cluster in &run.clusters {
            let (leading, trailing) = if cluster.direction == crate::core::text_shaper::TextDirection::LeftToRight {
                (cluster.source.start, cluster.source.end)
            } else {
                (cluster.source.end, cluster.source.start)
            };

            if target_x >= cluster.x_start && target_x <= cluster.x_end {
                return if target_x < (cluster.x_start + cluster.x_end) * 0.5 { leading } else { trailing };
            }

            for (x, offset) in [(cluster.x_start, leading), (cluster.x_end, trailing)] {
                let distance = (target_x - x).abs();
                if distance <= best.0 {
                    best = (distance, offset);
                }
            }
        }
        return best.1;
    }

    // Legacy runs pair glyph midpoints with scalar starts by index.
    let text = &run.text;
    let char_byte_offsets: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let mut x = 0.0_f32;

    for (glyph_idx, glyph) in run.glyphs.iter().enumerate() {
        let mid = x + glyph.advance / 2.0;
        if target_x < mid {
            return char_byte_offsets.get(glyph_idx).copied().unwrap_or(text.len());
        }
        x += glyph.advance;
    }
    text.len()
}

/// Maps a source byte offset to an x coordinate relative to the run origin.
///
/// For cluster lookup, clamps the offset to the text length. Prefers the
/// source-start edge of the first cluster that starts at or contains the
/// offset, then the source-end edge of a cluster ending there. Each
/// cluster's direction determines which visual edge to use.
///
/// With no matching cluster, the glyph-advance fallback maps offset `0`
/// to `0.0` and offsets at or beyond the text length to `run.width`.
pub fn x_for_offset(run: &GlyphRun, byte_offset: usize) -> f32 {
    if !run.clusters.is_empty() {
        let offset = byte_offset.min(run.text.len());
        if let Some(cluster) = run
            .clusters
            .iter()
            .find(|cluster| cluster.source.start == offset || cluster.source.contains(&offset))
        {
            return if cluster.direction == crate::core::text_shaper::TextDirection::LeftToRight {
                cluster.x_start
            } else {
                cluster.x_end
            };
        }

        if let Some(cluster) = run.clusters.iter().find(|cluster| cluster.source.end == offset) {
            return if cluster.direction == crate::core::text_shaper::TextDirection::LeftToRight {
                cluster.x_end
            } else {
                cluster.x_start
            };
        }
    }

    let text = &run.text;

    // The fallback source start is the run origin.
    if byte_offset == 0 {
        return 0.0;
    }

    // At or beyond the source end, use the full run advance.
    if byte_offset >= text.len() {
        return run.width;
    }

    let mut x = 0.0_f32;
    for (glyph_idx, (char_byte, _)) in text.char_indices().enumerate() {
        if char_byte >= byte_offset {
            return x;
        }
        if let Some(glyph) = run.glyphs.get(glyph_idx) {
            x += glyph.advance;
        }
    }
    run.width
}

/// Builds run-local highlight spans for the source byte range `start..end`.
///
/// An empty or reversed range produces no spans. Visits positive-width
/// clusters whose source ranges overlap the selection, in run order.
/// A cluster joins the preceding span if it starts at or before that
/// span's end plus the bound cluster gap (zero when unbound) and `0.001`.
/// The merged span ends at the joining cluster's right edge. Several spans
/// may result.
///
/// Without clusters, [`x_for_offset`] supplies the endpoints for at most
/// one positive-width span. The caller supplies the height, vertical
/// offset, and color.
pub fn selection_spans(run: &GlyphRun, start: usize, end: usize, line_height: f32, y_offset: f32, color: Color) -> Vec<TextBackgroundSpan> {
    if start >= end {
        return Vec::new();
    }

    if !run.clusters.is_empty() {
        let mut spans: Vec<TextBackgroundSpan> = Vec::new();
        for cluster in run.clusters.iter().filter(|cluster| cluster.source.start < end && start < cluster.source.end) {
            if cluster.x_end <= cluster.x_start {
                continue;
            }

            if let Some(span) = spans.last_mut() {
                let previous_end = span.x_offset + span.width;
                if cluster.x_start <= previous_end + run.binding.as_ref().map_or(0.0, |binding| binding.cluster_gap().value()) + 0.001 {
                    span.width = cluster.x_end - span.x_offset;
                    continue;
                }
            }

            spans.push(TextBackgroundSpan {
                x_offset: cluster.x_start,
                y_offset,
                width: cluster.x_end - cluster.x_start,
                height: line_height,
                color,
            });
        }
        return spans;
    }

    // The advance fallback describes a single interval between the endpoints.
    let x_start = x_for_offset(run, start);
    let x_end = x_for_offset(run, end);
    let width = x_end - x_start;
    if width <= 0.0 {
        return Vec::new();
    }
    vec![TextBackgroundSpan {
        x_offset: x_start,
        y_offset,
        width,
        height: line_height,
        color,
    }]
}

/// Finds the UTF-8 byte range of a contiguous run of the same scalar class.
///
/// The classes are Unicode whitespace, alphanumeric or underscore, and
/// all other scalar values. Clamps the offset to the text length, then
/// starts at the last scalar with a byte offset at or before it.
/// At the end of nonempty text, selects the final class run. Empty text
/// yields `(0, 0)`.
pub fn find_word_boundaries(text: &str, byte_offset: usize) -> (usize, usize) {
    if text.is_empty() {
        return (0, 0);
    }
    let byte_offset = byte_offset.min(text.len());

    let chars: Vec<(usize, char)> = text.char_indices().collect();
    if chars.is_empty() {
        return (0, 0);
    }

    let char_idx = chars.iter().rposition(|&(i, _)| i <= byte_offset).unwrap_or(0);

    let classify = |ch: char| -> u8 {
        if ch.is_whitespace() {
            0
        } else if ch.is_alphanumeric() || ch == '_' {
            1
        } else {
            2
        }
    };

    let hit_class = classify(chars[char_idx].1);

    // Expand on each side until the class changes.
    let mut left = char_idx;
    while left > 0 && classify(chars[left - 1].1) == hit_class {
        left -= 1;
    }

    let mut right = char_idx;
    while right + 1 < chars.len() && classify(chars[right + 1].1) == hit_class {
        right += 1;
    }

    let start = chars[left].0;
    let end = if right + 1 < chars.len() { chars[right + 1].0 } else { text.len() };

    (start, end)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn ui_typography_selection_uses_source_cluster_edges() {
        use crate::core::text_engine::TextEngine;
        let mut fonts = crate::platform::font_manager::FontManager::new();
        let font_id = fonts
            .load_font_memory(std::sync::Arc::new(std::fs::read("/System/Library/Fonts/Supplemental/STIXGeneral.otf").unwrap()), None)
            .unwrap();
        let mut engine = crate::platform::font_manager_text_engine::FontManagerTextEngine::with_face_catalog(fonts.face_catalog(), font_id).unwrap();
        let style = crate::core::paragraph::TextStyle::default().with_size(24.0).with_cluster_gap(4.0).unwrap();
        for text in ["ffi e\u{301} Привет", "office", "e\u{301}x"] {
            let run = engine.shape_styled(text, Some(&style), 13.0).unwrap();
            assert!(run.clusters.iter().any(|cluster| text[cluster.source.clone()].chars().count() > 1));
            for cluster in &run.clusters {
                let middle = (cluster.x_start + cluster.x_end) * 0.5;
                assert_eq!(hit_test_run(&run, middle), cluster.source.end, "midpoint chooses visual trailing edge");
                assert_eq!(hit_test_run(&run, cluster.x_start), cluster.source.start);
                let spans = selection_spans(&run, cluster.source.start, cluster.source.start + 1, run.height, 0.0, Color::WHITE);
                assert_eq!(spans.len(), 1);
                assert!((spans[0].x_offset - cluster.x_start).abs() < 0.001);
                assert!((spans[0].width - (cluster.x_end - cluster.x_start)).abs() < 0.001);
            }
            let all = selection_spans(&run, 0, text.len(), run.height, 0.0, Color::WHITE);
            assert_eq!(all.len(), 1);
            assert!((all[0].width - run.width).abs() < 0.001);
            let mut selection = ReadOnlyTextSelection::new(TextSelectionPolicy::Enabled, text.into());
            selection.select_all();
            assert_eq!(selection.selected_text(), text);
        }
    }

    // --- Policy tests ---

    #[test]
    fn disabled_rejects_all_gestures() {
        let mut sel = ReadOnlyTextSelection::new(TextSelectionPolicy::Disabled, "hello world".into());
        assert!(!sel.pointer_down(3, 1, false, false, false));
        assert!(!sel.has_selection());
    }

    #[test]
    fn enabled_accepts_gestures() {
        let mut sel = ReadOnlyTextSelection::new(TextSelectionPolicy::Enabled, "hello world".into());
        assert!(sel.pointer_down(0, 1, false, false, false));
        sel.pointer_move(5);
        sel.pointer_up();
        assert!(sel.has_selection());
        assert_eq!(sel.selected_text(), "hello");
    }

    #[test]
    fn on_capture_requires_capture() {
        let mut sel = ReadOnlyTextSelection::new(TextSelectionPolicy::OnCapture, "hello world".into());
        // Not in capture — rejected.
        assert!(!sel.pointer_down(0, 1, false, false, false));
        // In capture — accepted.
        assert!(sel.pointer_down(0, 1, false, true, false));
    }

    #[test]
    fn on_modifier_requires_modifier() {
        let mut sel = ReadOnlyTextSelection::new(TextSelectionPolicy::OnModifier, "hello world".into());
        // No modifier — rejected.
        assert!(!sel.pointer_down(0, 1, false, false, false));
        // Modifier held — accepted.
        assert!(sel.pointer_down(0, 1, false, false, true));
    }

    // --- Selection mechanics ---

    #[test]
    fn click_clears_previous_selection() {
        let mut sel = ReadOnlyTextSelection::new(TextSelectionPolicy::Enabled, "hello world".into());
        sel.pointer_down(0, 1, false, false, false);
        sel.pointer_move(5);
        sel.pointer_up();
        assert!(sel.has_selection());

        // New click — clears.
        sel.pointer_down(6, 1, false, false, false);
        sel.pointer_up();
        assert!(!sel.has_selection());
    }

    #[test]
    fn shift_click_extends() {
        let mut sel = ReadOnlyTextSelection::new(TextSelectionPolicy::Enabled, "hello world".into());
        sel.pointer_down(0, 1, false, false, false);
        sel.pointer_up();
        // Shift+click at 5 — extends from anchor 0.
        sel.pointer_down(5, 1, true, false, false);
        sel.pointer_up();
        assert_eq!(sel.selected_text(), "hello");
    }

    #[test]
    fn select_all() {
        let mut sel = ReadOnlyTextSelection::new(TextSelectionPolicy::Enabled, "hello world".into());
        sel.select_all();
        assert_eq!(sel.selected_text(), "hello world");
    }

    #[test]
    fn readonly_selection_replacement_preserves_utf8_boundaries() {
        let mut sel = ReadOnlyTextSelection::new(TextSelectionPolicy::Enabled, "aβ long".into());
        assert!(sel.pointer_down(1, 1, false, false, false));
        sel.pointer_move(usize::MAX);
        assert_eq!(sel.selected_text(), "β long");

        sel.set_text("aβ long".into());
        assert_eq!(sel.range(), (1, 8));
        assert!(sel.is_dragging());

        sel.set_text("γ界".into());
        assert_eq!(sel.range(), (0, 0));
        assert!(!sel.is_dragging());
        assert_eq!(sel.copy_to_clipboard(), None);
        sel.pointer_move(usize::MAX);
        assert_eq!(sel.selected_text(), "");

        assert!(sel.pointer_down(3, 1, false, false, false));
        assert_eq!(sel.range(), (2, 2));
        sel.pointer_move(1);
        assert_eq!(sel.selected_text(), "γ");
        sel.pointer_move(usize::MAX);
        sel.pointer_up();
        assert_eq!(sel.copy_to_clipboard().as_deref(), Some("界"));
    }

    #[test]
    fn copy_to_clipboard_empty_returns_none() {
        let sel = ReadOnlyTextSelection::new(TextSelectionPolicy::Enabled, "hello".into());
        assert!(sel.copy_to_clipboard().is_none());
    }

    #[test]
    fn copy_to_clipboard_with_selection() {
        let mut sel = ReadOnlyTextSelection::new(TextSelectionPolicy::Enabled, "hello world".into());
        sel.pointer_down(0, 1, false, false, false);
        sel.pointer_move(5);
        sel.pointer_up();
        assert_eq!(sel.copy_to_clipboard(), Some("hello".into()));
    }

    // --- Word boundary tests ---

    #[test]
    fn word_boundary_simple() {
        let (s, e) = find_word_boundaries("hello world", 2);
        assert_eq!(&"hello world"[s..e], "hello");
    }

    #[test]
    fn word_boundary_space() {
        let (s, e) = find_word_boundaries("hello world", 5);
        assert_eq!(&"hello world"[s..e], " ");
    }

    #[test]
    fn word_boundary_end() {
        let (s, e) = find_word_boundaries("hello", 5);
        // At end of text — should return last word.
        assert_eq!(s, 0);
        assert_eq!(e, 5);
    }

    #[test]
    fn word_boundary_empty() {
        let (s, e) = find_word_boundaries("", 0);
        assert_eq!((s, e), (0, 0));
    }

    #[test]
    fn word_boundary_punctuation() {
        let (s, e) = find_word_boundaries("a.b", 1);
        assert_eq!(&"a.b"[s..e], ".");
    }

    // --- Double-click word selection ---

    #[test]
    fn double_click_selects_word() {
        let mut sel = ReadOnlyTextSelection::new(TextSelectionPolicy::Enabled, "hello world".into());
        sel.pointer_down(2, 2, false, false, false);
        sel.pointer_up();
        assert_eq!(sel.selected_text(), "hello");
    }

    // --- Triple-click select all ---

    #[test]
    fn triple_click_selects_all() {
        let mut sel = ReadOnlyTextSelection::new(TextSelectionPolicy::Enabled, "hello world".into());
        sel.pointer_down(2, 3, false, false, false);
        sel.pointer_up();
        assert_eq!(sel.selected_text(), "hello world");
    }
}
