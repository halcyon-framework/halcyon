// RFC-HAL-109 Stage K.6: TextArea Scenario Runner
//
// Deterministic execution engine that drives TextArea through real handle_event
// calls, forcing the full pipeline: event → mutation → layout → focus visibility → paint-math.
//
// Purpose: Make bugs reproducible by step number and invariant name.
// This is NOT about fixing behavior - it's about making the engine confess.

use halcyon::core::editing::ClusterBoundary;
use halcyon::core::event::{Event, EventPhase, KeyCode, KeyEvent, Modifiers};
use halcyon::core::math::RectF;
use halcyon::core::widget::{EventContext, Widget};
use halcyon::widgets::text_area::{TextArea, TextAreaConfig};
use halcyon::widgets::text_widget_test_harness::TextWidgetTestHarness;

// ============================================================================
// Scenario Step Enum
// ============================================================================

#[derive(Debug, Clone)]
enum ScenarioStep {
    Setup {
        text: String,
        cursor: usize,
        viewport_height: f32,
        widget_rect: RectF,
    },
    Key {
        code: KeyCode,
        modifiers: Modifiers,
    },
    AssertCaretVisible,
    AssertCursor {
        pos: usize,
    },
}

// ============================================================================
// Failure Report
// ============================================================================

#[derive(Debug)]
struct ScenarioFailure {
    step_index: usize,
    step_desc: String,
    invariant: String,
    // State snapshot
    text_content: String,
    cursor_pos: usize,
    selection: (usize, usize),
    content_origin_y: f32,
    scroll_y: f32,
    viewport_height: f32,
    content_height: f32,
    caret_rect: Option<RectF>,
    clip_rect: RectF,
    is_auto_height: bool,
    layout_dirty: bool,
    needs_focus_update: bool,
}

impl std::fmt::Display for ScenarioFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "=== SCENARIO FAILURE ===")?;
        writeln!(f, "Step {}: {}", self.step_index, self.step_desc)?;
        writeln!(f, "Invariant violated: {}", self.invariant)?;
        writeln!(f, "")?;
        writeln!(f, "--- State Snapshot ---")?;
        writeln!(f, "text: {:?}", self.text_content)?;
        writeln!(f, "cursor_pos: {}", self.cursor_pos)?;
        writeln!(f, "selection: {:?}", self.selection)?;
        writeln!(f, "content_origin_y: {}", self.content_origin_y)?;
        writeln!(f, "scroll_y: {}", self.scroll_y)?;
        writeln!(f, "viewport_height: {}", self.viewport_height)?;
        writeln!(f, "content_height: {}", self.content_height)?;
        writeln!(f, "caret_rect: {:?}", self.caret_rect)?;
        writeln!(f, "clip_rect: {:?}", self.clip_rect)?;
        writeln!(f, "is_auto_height: {}", self.is_auto_height)?;
        writeln!(f, "layout_dirty: {}", self.layout_dirty)?;
        writeln!(f, "needs_focus_update: {}", self.needs_focus_update)?;
        Ok(())
    }
}

// ============================================================================
// Scenario Runner
// ============================================================================

struct ScenarioRunner {
    ta: TextArea,
    line_height: f32,
    char_width: f32,
}

impl ScenarioRunner {
    fn new() -> Self {
        let mut ta = TextArea::new();
        ta.set_focused_for_test(true);
        ta.set_config_for_test(TextAreaConfig {
            placeholder: None,
            is_read_only: false,
            is_enabled: true,
            ..Default::default()
        });
        ta.set_caret_visible_for_test(true);

        Self {
            ta,
            line_height: 20.0,
            char_width: 10.0,
        }
    }

    fn run(&mut self, steps: &[ScenarioStep]) -> Result<(), ScenarioFailure> {
        for (idx, step) in steps.iter().enumerate() {
            self.execute_step(idx, step)?;
        }
        Ok(())
    }

    fn execute_step(&mut self, idx: usize, step: &ScenarioStep) -> Result<(), ScenarioFailure> {
        match step {
            ScenarioStep::Setup {
                text,
                cursor,
                viewport_height,
                widget_rect,
            } => {
                self.do_setup(text, *cursor, *viewport_height, *widget_rect);
                Ok(())
            }
            ScenarioStep::Key { code, modifiers } => {
                self.do_key(*code, *modifiers);
                Ok(())
            }
            ScenarioStep::AssertCaretVisible => self.check_caret_visible(idx, step),
            ScenarioStep::AssertCursor { pos } => self.check_cursor(idx, step, *pos),
        }
    }

    fn do_setup(&mut self, text: &str, cursor: usize, _viewport_height: f32, widget_rect: RectF) {
        // Set document content
        self.ta = TextArea::new().with_text(text);
        self.ta.set_focused_for_test(true);
        self.ta.set_config_for_test(TextAreaConfig {
            placeholder: None,
            is_read_only: false,
            is_enabled: true,
            ..Default::default()
        });
        self.ta.set_caret_visible_for_test(true);

        // Build boundaries from text
        let boundaries = self.make_boundaries(text);
        let line_count = text.lines().count().max(1);

        self.ta.set_boundaries_for_test(boundaries);
        self.ta.set_cached_doc_len_for_test(text.len());
        self.ta.set_lines_for_test(line_count, self.line_height);

        // Compute content height
        let content_height = line_count as f32 * self.line_height;

        // Set widget_rect and initial scroll state (with rough viewport estimate)
        // This is needed because text_viewport() reads content_size from scroll state
        // to determine scrollbar visibility for gutter reservation.
        self.ta.set_widget_rect_for_test(widget_rect);
        let base_h = (widget_rect.height - 16.0).max(0.0); // widget_rect - 2*PADDING
        self.ta
            .set_scroll_state_for_test(base_h, content_height, 0.0);

        // Now get effective viewport after gutter reservation
        // (text_viewport accounts for scrollbar gutter when content > viewport)
        let effective_viewport = self.ta.debug_text_viewport_for_test();
        let effective_height = effective_viewport.height;

        // Update scroll state with the correct effective viewport
        self.ta
            .set_scroll_state_for_test(effective_height, content_height, 0.0);

        // Set cursor and selection
        self.ta.set_cursor_for_test(cursor);
        self.ta.set_selection_for_test(cursor, cursor);

        // K6: Clear layout_dirty after manual cache rebuild (simulates layout() completion)
        self.ta.clear_layout_dirty_for_test();

        // Flush focus visibility (this may adjust scroll target)
        self.ta.flush_focus_visibility_for_test();

        // K6: Sync visual offset with target AFTER focus visibility adjustment
        let final_scroll = self.ta.scroll_y_for_test();
        self.ta.set_visual_scroll_for_test(final_scroll);
    }

    fn do_key(&mut self, code: KeyCode, modifiers: Modifiers) {
        let event = Event::Key(KeyEvent {
            key_code: code,
            is_down: true,
            is_repeat: false,
            modifiers,
            text: None,
        });

        let mut cx = test_event_context();
        self.ta.handle_event(&mut cx, &event, EventPhase::Target);

        // After mutation, rebuild boundaries from new text
        let text = self.ta.text().to_string();
        let boundaries = self.make_boundaries(&text);
        let line_count = text.lines().count().max(1);

        self.ta.set_boundaries_for_test(boundaries);
        self.ta.set_cached_doc_len_for_test(text.len());
        self.ta.set_lines_for_test(line_count, self.line_height);

        // Update content height in scroll state
        let content_height = line_count as f32 * self.line_height;
        let scroll = self.ta.scroll_y_for_test();
        let viewport_height = self.ta.clip_rect_for_test().height;
        self.ta
            .set_scroll_state_for_test(viewport_height, content_height, scroll);

        // K6: Clear layout_dirty after manual cache rebuild (simulates layout() completion)
        self.ta.clear_layout_dirty_for_test();

        // Flush deferred focus visibility (simulates layout() completion)
        self.ta.flush_focus_visibility_for_test();

        // K6: Sync visual offset with target (simulates animation completion)
        let final_scroll = self.ta.scroll_y_for_test();
        self.ta.set_visual_scroll_for_test(final_scroll);
    }

    fn make_boundaries(&self, text: &str) -> Vec<ClusterBoundary> {
        let mut boundaries = Vec::new();
        let mut byte_offset = 0;

        let lines: Vec<&str> = if text.is_empty() {
            vec![""]
        } else {
            text.split('\n').collect()
        };

        for (line_idx, line) in lines.iter().enumerate() {
            for (char_idx, ch) in line.char_indices() {
                boundaries.push(ClusterBoundary {
                    byte_start: byte_offset + char_idx,
                    byte_end: byte_offset + char_idx + ch.len_utf8(),
                    line_index: line_idx,
                    x_logical: char_idx as f32 * self.char_width,
                });
            }

            let is_last_line = line_idx == lines.len() - 1;
            if is_last_line {
                // Sentinel at end of document
                boundaries.push(ClusterBoundary {
                    byte_start: byte_offset + line.len(),
                    byte_end: byte_offset + line.len(),
                    line_index: line_idx,
                    x_logical: line.len() as f32 * self.char_width,
                });
            } else {
                // Boundary for newline character
                boundaries.push(ClusterBoundary {
                    byte_start: byte_offset + line.len(),
                    byte_end: byte_offset + line.len() + 1,
                    line_index: line_idx,
                    x_logical: line.len() as f32 * self.char_width,
                });
                byte_offset += line.len() + 1; // +1 for newline
            }
        }

        boundaries
    }

    fn snapshot(&self) -> ScenarioFailure {
        let scroll_y = self.ta.scroll_y_for_test();
        let effective_offset = self.ta.effective_vertical_offset_for_test();
        let clip_rect = self.ta.clip_rect_for_test();

        ScenarioFailure {
            step_index: 0,
            step_desc: String::new(),
            invariant: String::new(),
            text_content: self.ta.text().to_string(),
            cursor_pos: self.ta.cursor_byte_pos_for_test(),
            selection: self.ta.selection_range_for_test(),
            content_origin_y: self.ta.content_origin_y_for_test(),
            scroll_y,
            viewport_height: clip_rect.height,
            content_height: self.ta.text().lines().count().max(1) as f32 * self.line_height,
            caret_rect: self.ta.caret_rect_for_test(effective_offset),
            clip_rect,
            is_auto_height: self.ta.is_auto_height_mode_for_test(),
            layout_dirty: self.ta.layout_dirty_for_test(),
            needs_focus_update: self.ta.needs_focus_visibility_update_for_test(),
        }
    }

    fn check_caret_visible(
        &self,
        step_idx: usize,
        step: &ScenarioStep,
    ) -> Result<(), ScenarioFailure> {
        let effective_offset = self.ta.effective_vertical_offset_for_test();
        let caret_rect = self.ta.caret_rect_for_test(effective_offset);
        let clip_rect = self.ta.clip_rect_for_test();

        let caret = match caret_rect {
            Some(r) => r,
            None => {
                let mut failure = self.snapshot();
                failure.step_index = step_idx;
                failure.step_desc = format!("{:?}", step);
                failure.invariant = "CARET_VISIBLE: caret_rect is None".to_string();
                return Err(failure);
            }
        };

        // Check: caret top >= clip top AND caret bottom <= clip bottom
        let caret_top = caret.y;
        let caret_bottom = caret.y + caret.height;
        let clip_top = clip_rect.y;
        let clip_bottom = clip_rect.y + clip_rect.height;

        // Allow small epsilon for floating point
        let eps = 0.5;
        if caret_top < clip_top - eps || caret_bottom > clip_bottom + eps {
            let mut failure = self.snapshot();
            failure.step_index = step_idx;
            failure.step_desc = format!("{:?}", step);
            failure.invariant = format!(
                "CARET_VISIBLE: caret [{:.1}, {:.1}] outside clip [{:.1}, {:.1}]",
                caret_top, caret_bottom, clip_top, clip_bottom
            );
            return Err(failure);
        }

        Ok(())
    }

    fn check_cursor(
        &self,
        step_idx: usize,
        step: &ScenarioStep,
        expected: usize,
    ) -> Result<(), ScenarioFailure> {
        let actual = self.ta.cursor_byte_pos_for_test();
        if actual != expected {
            let mut failure = self.snapshot();
            failure.step_index = step_idx;
            failure.step_desc = format!("{:?}", step);
            failure.invariant = format!("CURSOR: expected {}, got {}", expected, actual);
            return Err(failure);
        }
        Ok(())
    }
}

// ============================================================================
// Test Helpers
// ============================================================================

fn test_event_context() -> EventContext<'static> {
    use halcyon::utils::id::TreeWidgetId;
    EventContext::new(
        TreeWidgetId(0),
        std::ptr::null_mut(),
        0,
        std::ptr::null_mut(),
    )
}

fn setup(text: &str, cursor: usize, viewport_height: f32) -> ScenarioStep {
    ScenarioStep::Setup {
        text: text.to_string(),
        cursor,
        viewport_height,
        widget_rect: RectF::new(0.0, 0.0, 200.0, viewport_height + 16.0), // +16 for padding
    }
}

fn key(code: KeyCode) -> ScenarioStep {
    ScenarioStep::Key {
        code,
        modifiers: Modifiers::default(),
    }
}

fn assert_caret_visible() -> ScenarioStep {
    ScenarioStep::AssertCaretVisible
}

fn assert_cursor(pos: usize) -> ScenarioStep {
    ScenarioStep::AssertCursor { pos }
}

// ============================================================================
// Mandatory Test Scripts
// ============================================================================

/// Script 1: ENTER at BOL repeatedly
/// Bug: Pressing ENTER at beginning of line should keep caret visible
/// Use small viewport to force auto-height origin adjustment.
/// Note: viewport_height=56.0 gives ~44px effective after scrollbar gutter (10px + 2px gap).
#[test]
fn scenario_enter_at_bol_repeatedly() {
    let mut runner = ScenarioRunner::new();

    // Viewport ~2 lines after gutter reservation
    // After 3+ ENTERs, content will exceed viewport
    let result = runner.run(&[
        setup("Welcome", 0, 56.0),
        assert_caret_visible(),
        key(KeyCode::Enter), // Line 0: empty, Line 1: "Welcome", cursor at line 1 start
        assert_caret_visible(),
        key(KeyCode::Enter), // Line 0: empty, Line 1: empty, Line 2: "Welcome"
        assert_caret_visible(),
        key(KeyCode::Enter), // Now 4 lines, viewport shows 2
        assert_caret_visible(),
        key(KeyCode::Enter), // 5 lines
        assert_caret_visible(),
        key(KeyCode::Enter), // 6 lines - caret must still be visible
        assert_caret_visible(),
    ]);

    if let Err(failure) = result {
        panic!("{}", failure);
    }
}

/// Script 2: UP/DOWN disappearance
/// Bug: Moving caret UP causes it to disappear, DOWN brings it back
/// Use small viewport to force scroll/origin adjustment.
/// Note: viewport_height=56.0 gives ~44px effective after scrollbar gutter (10px + 2px gap).
#[test]
fn scenario_up_down_disappearance() {
    let mut runner = ScenarioRunner::new();

    // 5 lines (100px content), viewport shows ~2 lines after gutter reservation
    // Start at bottom, navigate up past visible area
    let result = runner.run(&[
        setup("a\nb\nc\nd\ne", 8, 56.0), // cursor at 'e' (last line)
        assert_caret_visible(),
        key(KeyCode::Up), // Move to 'd'
        assert_caret_visible(),
        key(KeyCode::Up), // Move to 'c'
        assert_caret_visible(),
        key(KeyCode::Up), // Move to 'b' - requires scroll/origin adjustment
        assert_caret_visible(),
        key(KeyCode::Up), // Move to 'a' - requires scroll/origin adjustment
        assert_caret_visible(),
        key(KeyCode::Down), // Back to 'b'
        assert_caret_visible(),
        key(KeyCode::Down), // Back to 'c'
        assert_caret_visible(),
        key(KeyCode::Down), // Back to 'd'
        assert_caret_visible(),
        key(KeyCode::Down), // Back to 'e'
        assert_caret_visible(),
    ]);

    if let Err(failure) = result {
        panic!("{}", failure);
    }
}

/// Script 3: ENTER only works once
/// Bug: Multiple ENTERs should each insert a newline and advance cursor
#[test]
fn scenario_enter_only_works_once() {
    let mut runner = ScenarioRunner::new();

    let result = runner.run(&[
        setup("abc", 0, 100.0),
        assert_cursor(0),
        key(KeyCode::Enter),
        assert_cursor(1), // After first \n
        key(KeyCode::Enter),
        assert_cursor(2), // After second \n
        key(KeyCode::Enter),
        assert_cursor(3), // After third \n
        assert_caret_visible(),
    ]);

    if let Err(failure) = result {
        panic!("{}", failure);
    }
}

// ============================================================================
// Additional Diagnostic Tests
// ============================================================================

/// Sanity check: Basic setup and navigation works
#[test]
fn scenario_basic_sanity() {
    let mut runner = ScenarioRunner::new();

    let result = runner.run(&[
        setup("Hello", 0, 100.0),
        assert_cursor(0),
        assert_caret_visible(),
        key(KeyCode::Right),
        assert_cursor(1),
        assert_caret_visible(),
        key(KeyCode::End),
        assert_cursor(5),
        assert_caret_visible(),
    ]);

    if let Err(failure) = result {
        panic!("{}", failure);
    }
}

// ============================================================================
// RFC-HAL-109 Stage L.1: Empty Line Box Generation Tests
// ============================================================================

/// L1.INV1/L1.INV3: Empty document must have caret visible at position 0.
/// Bug: Empty document might have zero line boxes, causing caret to have no anchor.
#[test]
fn scenario_l1_empty_document() {
    let mut runner = ScenarioRunner::new();

    let result = runner.run(&[
        setup("", 0, 100.0),
        assert_cursor(0),
        assert_caret_visible(),
    ]);

    if let Err(failure) = result {
        panic!("{}", failure);
    }
}

/// L1.INV1/L1.INV3: Leading empty lines must have caret visible on each.
/// Bug: Empty lines might not produce line boxes, making caret invisible.
#[test]
fn scenario_l1_leading_empty_lines() {
    let mut runner = ScenarioRunner::new();

    // Text = "\n\nabc" (two leading empty lines)
    // Navigate through all positions to verify caret visibility
    let result = runner.run(&[
        setup("\n\nabc", 0, 100.0), // Start at beginning (first empty line)
        assert_cursor(0),
        assert_caret_visible(),
        key(KeyCode::Down), // Move to second empty line
        assert_cursor(1),
        assert_caret_visible(),
        key(KeyCode::Down), // Move to "abc" line
        assert_cursor(2),
        assert_caret_visible(),
    ]);

    if let Err(failure) = result {
        panic!("{}", failure);
    }
}

/// L1.INV1/L1.INV3: Document with only empty lines must have caret visible on each.
/// Bug: All-empty document might not produce any line boxes.
#[test]
fn scenario_l1_only_empty_lines() {
    let mut runner = ScenarioRunner::new();

    // Text = "\n\n\n" (4 logical lines: empty, empty, empty, empty)
    let result = runner.run(&[
        setup("\n\n\n", 0, 100.0), // Start at line 0
        assert_cursor(0),
        assert_caret_visible(),
        key(KeyCode::Down), // Line 1
        assert_cursor(1),
        assert_caret_visible(),
        key(KeyCode::Down), // Line 2
        assert_cursor(2),
        assert_caret_visible(),
        key(KeyCode::Down), // Line 3 (final empty line after last \n)
        assert_cursor(3),
        assert_caret_visible(),
        // Navigate back up
        key(KeyCode::Up), // Line 2
        assert_cursor(2),
        assert_caret_visible(),
        key(KeyCode::Up), // Line 1
        assert_cursor(1),
        assert_caret_visible(),
        key(KeyCode::Up), // Line 0
        assert_cursor(0),
        assert_caret_visible(),
    ]);

    if let Err(failure) = result {
        panic!("{}", failure);
    }
}

/// L1.INV1/L1.INV3: ENTER at BOL repeatedly must keep caret visible on each empty line.
/// This is the primary symptom bug - caret disappears after creating empty lines.
/// Note: This is similar to scenario_enter_at_bol_repeatedly but focuses on L1 invariants.
#[test]
fn scenario_l1_enter_at_bol_creates_visible_empty_lines() {
    let mut runner = ScenarioRunner::new();

    // Small viewport (~2 lines after gutter) to stress auto-height origin adjustment
    let result = runner.run(&[
        setup("abc", 0, 56.0),
        assert_cursor(0),
        assert_caret_visible(),
        key(KeyCode::Enter), // Creates empty line 0, cursor at line 1 byte 1
        assert_cursor(1),
        assert_caret_visible(),
        key(KeyCode::Enter), // Creates another empty line, cursor at line 2 byte 2
        assert_cursor(2),
        assert_caret_visible(),
        key(KeyCode::Enter), // Creates another empty line, cursor at line 3 byte 3
        assert_cursor(3),
        assert_caret_visible(),
        // Navigate UP through the empty lines - caret must remain visible
        key(KeyCode::Up),
        assert_caret_visible(),
        key(KeyCode::Up),
        assert_caret_visible(),
        key(KeyCode::Up),
        assert_cursor(0), // Back at the first empty line
        assert_caret_visible(),
    ]);

    if let Err(failure) = result {
        panic!("{}", failure);
    }
}
