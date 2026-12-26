// SPEC-HAL-109 Stage F: Shared editing logic for TextField and TextArea
//
// ============================================================================
// DELEGATE CONTRACT
// ============================================================================
//
// Snapshot capture and history recording are explicit helpers. The IME
// preedit helper captures a baseline and suspends recording when it creates
// that snapshot. IME cancellation and undo/redo resume recording.
//
// Widgets admit edits and own clipboard access, revision tracking, and
// layout invalidation. Undo and redo set the supplied layout-dirty flag
// when they restore a snapshot.
//
// INV-F.D1 requires all delegate state to be passed explicitly.
// INV-F.D2 leaves policy decisions with the widget.
// INV-F.D3 requires TextField and TextArea to share the delegate call
// structure.
//
// ============================================================================
//
// ============================================================================
// SPEC-HAL-159: TEXT OWNERSHIP INVARIANTS (Negative Constraints)
// ============================================================================
//
// These invariants define what text widgets MUST NOT do. Violations are
// structural defects that cannot be "fixed later" — they indicate incorrect
// architecture.
//
// INV-TEXT-NO-DOC-MUTATE-PAINT:
//   Widgets MUST NOT mutate document (TextDocument) during paint.
//   Document mutations occur ONLY during event handlers.
//
// INV-TEXT-NO-SEL-MUTATE-PAINT:
//   Widgets MUST NOT mutate selection (Selection, TextCursor.pos) during paint.
//   Selection mutations occur ONLY during event handlers.
//
// INV-TEXT-NO-DOC-MUTATE-LAYOUT:
//   Layout phase MUST NOT mutate document content.
//   Layout may only read document to compute layout cache.
//
// INV-TEXT-CACHE-LAYOUT-ONLY:
//   Text layout cache (lines, boundaries, metrics) may ONLY be written during
//   layout phase. Paint and event handlers read-only.
//
// INV-TEXT-BLINK-VISUAL-ONLY:
//   Caret blink state (blink_last_ms, blink_caret_visible) is visual-only.
//   Must use AllowPaintMutationGuard when mutated during paint.
//   Field names MUST use `blink_` prefix per INV-WIDGET-VISUAL-PREFIX.
//
// INV-TEXT-SINGLE-OWNER:
//   Each text concern has exactly one owner:
//   - Document content: Input/edit reducers (event phase)
//   - Selection/cursor position: Input/commands (event phase)
//   - Layout cache: Layout phase
//   - Blink state: Paint phase (with guard)
//
// Enforcement:
//   - Grep: no document mutation in paint()
//   - Grep: no selection mutation in paint()
//   - Grep: blink fields use blink_* prefix
//   - Code review: new text state requires explicit phase documentation
//
// ============================================================================

use std::cell::Cell;

use crate::core::{
    editing::{
        ClusterBoundary, Selection, TextCursor, TextEditOp, apply_edit_op, apply_insert_op, move_end, move_end_select, move_home, move_home_select,
        move_left_collapse, move_left_select, move_right_collapse, move_right_select, move_word_left, move_word_left_select, move_word_right,
        move_word_right_select,
    },
    editing_history::{EditKind, EditSnapshot, UndoHistory},
    event::Modifiers,
};

// ============================================================================
// Debug Assertions (zero cost in release)
// ============================================================================

#[inline]
fn debug_assert_cursor_in_bounds(cursor: &TextCursor, doc_len: usize) {
    debug_assert!(cursor.pos <= doc_len, "cursor.pos ({}) must be <= doc_len ({})", cursor.pos, doc_len);
}

#[inline]
fn debug_assert_selection_in_bounds(selection: &Selection, doc_len: usize) {
    debug_assert!(selection.anchor <= doc_len, "selection.anchor ({}) must be <= doc_len ({})", selection.anchor, doc_len);
    debug_assert!(selection.head <= doc_len, "selection.head ({}) must be <= doc_len ({})", selection.head, doc_len);
}

#[inline]
fn debug_assert_cursor_on_boundary(cursor: &TextCursor, boundaries: &[ClusterBoundary]) {
    if boundaries.is_empty() {
        debug_assert!(cursor.pos == 0, "cursor.pos must be 0 for empty boundaries");
        return;
    }

    // A nonempty boundary list admits cluster starts and the final cluster's end.
    let on_boundary = boundaries.iter().any(|b| b.byte_start == cursor.pos) || cursor.pos == boundaries.last().map(|b| b.byte_end).unwrap_or(0);
    debug_assert!(on_boundary, "cursor.pos ({}) must be on a cluster boundary", cursor.pos);
}

#[inline]
fn debug_assert_cursor_selection_coherent(cursor: &TextCursor, selection: &Selection) {
    debug_assert!(cursor.pos == selection.head, "cursor.pos ({}) must equal selection.head ({}) after mutation", cursor.pos, selection.head);
}

// ============================================================================
// Caret Blink
// ============================================================================

/// Toggle a focused caret once when the supplied blink interval is reached.
///
/// Uses saturating elapsed time and stores `now_ms` on a toggle under the
/// existing paint-mutation guard. The caller supplies focus, time and interval.
pub fn update_caret_blink(focused: bool, last_blink_ms: &Cell<u64>, caret_visible: &Cell<bool>, now_ms: u64, blink_interval_ms: u64) {
    if !focused {
        return;
    }

    let last_ms = last_blink_ms.get();
    if now_ms.saturating_sub(last_ms) >= blink_interval_ms {
        // SPEC-HAL-146: Open paint-mutation allow window for caret blink updates
        let _allow = crate::core::rect_authority::AllowPaintMutationGuard::enter();
        crate::core::rect_authority::assert_paint_mutation_authorized("update_caret_blink: caret_visible/last_blink_ms");
        caret_visible.set(!caret_visible.get());
        last_blink_ms.set(now_ms);
    }
}

/// Make the caret visible and store `now_ms` as its last blink time.
pub fn reset_caret_blink(last_blink_ms: &Cell<u64>, caret_visible: &Cell<bool>, now_ms: u64) {
    caret_visible.set(true);
    last_blink_ms.set(now_ms);
}

// ============================================================================
// Undo/Redo Pipeline
// ============================================================================

/// Clone the supplied text and capture the cursor and selection byte offsets.
pub fn capture_snapshot(text: &str, cursor: &TextCursor, selection: &Selection) -> EditSnapshot {
    EditSnapshot::capture(text, cursor, selection)
}

/// Capture the post-edit state and record it with the supplied before snapshot,
/// edit kind and timestamp.
///
/// Call after the edit. The after snapshot is captured even when history
/// recording is suspended.
pub fn record_edit(
    undo_history: &mut UndoHistory,
    text: &str,
    cursor: &TextCursor,
    selection: &Selection,
    before: EditSnapshot,
    kind: EditKind,
    timestamp_ms: u64,
) {
    let after = EditSnapshot::capture(text, cursor, selection);
    undo_history.record(before, after, kind, timestamp_ms);
}

/// Restore the before snapshot from the latest undo transaction.
///
/// Discards the saved IME snapshot and resumes history recording before
/// checking for undo. Returns `false` if the stack is empty. On restoration,
/// sets `layout_dirty` and returns `true`. The caller handles revision
/// tracking, layout invalidation and blink reset.
pub fn perform_undo(
    ime_snapshot: &mut Option<EditSnapshot>,
    undo_history: &mut UndoHistory,
    document_content: &mut String,
    cursor: &mut TextCursor,
    selection: &mut Selection,
    layout_dirty: &Cell<bool>,
) -> bool {
    // Discard the saved baseline and resume recording before consulting history.
    *ime_snapshot = None;
    undo_history.resume();

    if let Some(snapshot) = undo_history.undo() {
        let snapshot = snapshot.clone();
        snapshot.restore(document_content, cursor, selection);
        layout_dirty.set(true);
        true
    } else {
        false
    }
}

/// Restore the after snapshot from the latest redo transaction.
///
/// Discards the saved IME snapshot and resumes history recording before
/// checking for redo. Returns `false` if the stack is empty. On restoration,
/// sets `layout_dirty` and returns `true`. The caller handles revision
/// tracking, layout invalidation and blink reset.
pub fn perform_redo(
    ime_snapshot: &mut Option<EditSnapshot>,
    undo_history: &mut UndoHistory,
    document_content: &mut String,
    cursor: &mut TextCursor,
    selection: &mut Selection,
    layout_dirty: &Cell<bool>,
) -> bool {
    // Discard the saved baseline and resume recording before consulting history.
    *ime_snapshot = None;
    undo_history.resume();

    if let Some(snapshot) = undo_history.redo() {
        let snapshot = snapshot.clone();
        snapshot.restore(document_content, cursor, selection);
        layout_dirty.set(true);
        true
    } else {
        false
    }
}

// ============================================================================
// Horizontal Navigation
// ============================================================================

/// Move left using the supplied text and matching cluster boundaries.
///
/// Alt on macOS and Control on other targets select word movement. Shift
/// extends the selection. Ordinary unshifted movement can collapse a selection.
pub fn handle_left_key(cursor: &mut TextCursor, selection: &mut Selection, boundaries: &[ClusterBoundary], text: &str, modifiers: &Modifiers) {
    #[cfg(target_os = "macos")]
    let word_mod = modifiers.alt;
    #[cfg(not(target_os = "macos"))]
    let word_mod = modifiers.ctrl;

    if word_mod && modifiers.shift {
        move_word_left_select(cursor, selection, boundaries, text);
    } else if word_mod {
        move_word_left(cursor, selection, boundaries, text);
    } else if modifiers.shift {
        move_left_select(cursor, selection, boundaries);
    } else {
        move_left_collapse(cursor, selection, boundaries);
    }

    debug_assert_cursor_in_bounds(cursor, text.len());
    debug_assert_selection_in_bounds(selection, text.len());
    debug_assert_cursor_on_boundary(cursor, boundaries);
    debug_assert_cursor_selection_coherent(cursor, selection);
}

/// Move right using the supplied text and matching cluster boundaries.
///
/// Alt on macOS and Control on other targets select word movement. Shift
/// extends the selection. Ordinary unshifted movement can collapse a selection.
pub fn handle_right_key(cursor: &mut TextCursor, selection: &mut Selection, boundaries: &[ClusterBoundary], text: &str, modifiers: &Modifiers) {
    #[cfg(target_os = "macos")]
    let word_mod = modifiers.alt;
    #[cfg(not(target_os = "macos"))]
    let word_mod = modifiers.ctrl;

    if word_mod && modifiers.shift {
        move_word_right_select(cursor, selection, boundaries, text);
    } else if word_mod {
        move_word_right(cursor, selection, boundaries, text);
    } else if modifiers.shift {
        move_right_select(cursor, selection, boundaries);
    } else {
        move_right_collapse(cursor, selection, boundaries);
    }

    debug_assert_cursor_in_bounds(cursor, text.len());
    debug_assert_selection_in_bounds(selection, text.len());
    debug_assert_cursor_on_boundary(cursor, boundaries);
    debug_assert_cursor_selection_coherent(cursor, selection);
}

/// Move to the start in document order using the supplied cluster boundaries.
/// Extend the selection when `shift` is set.
pub fn handle_home_key(cursor: &mut TextCursor, selection: &mut Selection, boundaries: &[ClusterBoundary], shift: bool) {
    if shift {
        move_home_select(cursor, selection, boundaries);
    } else {
        move_home(cursor, selection, boundaries);
    }

    debug_assert_cursor_on_boundary(cursor, boundaries);
    debug_assert_cursor_selection_coherent(cursor, selection);
}

/// Move to the end in document order using the supplied cluster boundaries.
/// Extend the selection when `shift` is set.
pub fn handle_end_key(cursor: &mut TextCursor, selection: &mut Selection, boundaries: &[ClusterBoundary], shift: bool) {
    if shift {
        move_end_select(cursor, selection, boundaries);
    } else {
        move_end(cursor, selection, boundaries);
    }

    debug_assert_cursor_on_boundary(cursor, boundaries);
    debug_assert_cursor_selection_coherent(cursor, selection);
}

// ============================================================================
// Clipboard Operations
// ============================================================================

/// Borrow the text between the lower and upper selection byte offsets.
///
/// Returns `None` for a collapsed selection, out-of-range offsets, or an
/// endpoint inside a UTF-8 character.
pub fn get_selection_text<'a>(text: &'a str, selection: &Selection) -> Option<&'a str> {
    if selection.anchor == selection.head {
        return None;
    }

    let sel_start = selection.anchor.min(selection.head);
    let sel_end = selection.anchor.max(selection.head);
    text.get(sel_start..sel_end)
}

/// Delete the selected text for a cut.
///
/// The caller admits the cut, copies the nonempty selection to the clipboard,
/// and records the mutation as `EditKind::Cut`. With a collapsed selection,
/// the underlying forward delete can remove the next cluster.
pub fn perform_cut(document_content: &mut String, selection: &mut Selection, cursor: &mut TextCursor, boundaries: &[ClusterBoundary]) {
    apply_edit_op(document_content, selection, cursor, boundaries, TextEditOp::Delete);

    debug_assert_cursor_in_bounds(cursor, document_content.len());
    debug_assert_selection_in_bounds(selection, document_content.len());
    debug_assert_cursor_selection_coherent(cursor, selection);
}

/// Replace newline sequences with spaces for single-line paste.
///
/// Converts CRLF to LF, then remaining CR to LF, then each LF to a space.
/// Other whitespace is returned as supplied.
pub fn normalize_paste_newlines(mut text: String) -> String {
    text = text.replace("\r\n", "\n");
    text = text.replace('\r', "\n");
    text = text.replace('\n', " ");
    text
}

/// Insert the supplied paste text through the shared editing operation.
///
/// The caller admits the paste, reads and normalizes clipboard text according
/// to policy, records `EditKind::Paste`, and handles layout invalidation.
pub fn perform_paste(document_content: &mut String, selection: &mut Selection, cursor: &mut TextCursor, boundaries: &[ClusterBoundary], text: &str) {
    apply_insert_op(document_content, selection, cursor, boundaries, text);

    debug_assert_cursor_in_bounds(cursor, document_content.len());
    debug_assert_selection_in_bounds(selection, document_content.len());
    debug_assert_cursor_selection_coherent(cursor, selection);
}

// ============================================================================
// Text Insertion
// ============================================================================

/// Apply text insertion to the supplied document, cursor and selection.
///
/// The caller admits the edit, supplies matching cluster boundaries, and
/// handles recording and layout invalidation.
pub fn perform_text_insert(document_content: &mut String, selection: &mut Selection, cursor: &mut TextCursor, boundaries: &[ClusterBoundary], text: &str) {
    apply_insert_op(document_content, selection, cursor, boundaries, text);

    debug_assert_cursor_in_bounds(cursor, document_content.len());
    debug_assert_selection_in_bounds(selection, document_content.len());
    debug_assert_cursor_selection_coherent(cursor, selection);
}

/// Determine edit kind for text insertion based on selection state.
pub fn edit_kind_for_insert(selection: &Selection) -> EditKind {
    if selection.anchor != selection.head { EditKind::SelectionDelete } else { EditKind::Insert }
}

/// Determine edit kind for backspace based on selection state.
pub fn edit_kind_for_backspace(selection: &Selection) -> EditKind {
    if selection.anchor != selection.head { EditKind::SelectionDelete } else { EditKind::Backspace }
}

/// Determine edit kind for delete based on selection state.
pub fn edit_kind_for_delete(selection: &Selection) -> EditKind {
    if selection.anchor != selection.head { EditKind::SelectionDelete } else { EditKind::Delete }
}

/// Apply the shared backspace edit using the supplied cluster boundaries.
///
/// The caller admits the edit and handles recording and layout invalidation.
pub fn perform_backspace(document_content: &mut String, selection: &mut Selection, cursor: &mut TextCursor, boundaries: &[ClusterBoundary]) {
    apply_edit_op(document_content, selection, cursor, boundaries, TextEditOp::Backspace);

    debug_assert_cursor_in_bounds(cursor, document_content.len());
    debug_assert_selection_in_bounds(selection, document_content.len());
    debug_assert_cursor_selection_coherent(cursor, selection);
}

/// Apply the shared forward-delete edit using the supplied cluster boundaries.
///
/// The caller admits the edit and handles recording and layout invalidation.
pub fn perform_delete(document_content: &mut String, selection: &mut Selection, cursor: &mut TextCursor, boundaries: &[ClusterBoundary]) {
    apply_edit_op(document_content, selection, cursor, boundaries, TextEditOp::Delete);

    debug_assert_cursor_in_bounds(cursor, document_content.len());
    debug_assert_selection_in_bounds(selection, document_content.len());
    debug_assert_cursor_selection_coherent(cursor, selection);
}

// ============================================================================
// IME Handling
// ============================================================================

/// Start tracking a composition when preedit arrives with an empty snapshot slot.
///
/// Captures the supplied state, suspends history recording and returns `true`
/// when creating the snapshot. An existing snapshot yields `false`.
pub fn handle_ime_preedit(
    ime_snapshot: &mut Option<EditSnapshot>,
    undo_history: &mut UndoHistory,
    text: &str,
    cursor: &TextCursor,
    selection: &Selection,
) -> bool {
    if ime_snapshot.is_none() {
        *ime_snapshot = Some(EditSnapshot::capture(text, cursor, selection));
        undo_history.suspend();
        true
    } else {
        false
    }
}

/// Perform IME commit insertion.
///
/// # Preconditions (hard requirements)
/// - Widget MUST have called `undo_history.resume()` before this function
/// - Widget MUST have computed `before` snapshot before any mutable borrow
/// - Widget MUST record edit with EditKind::ImeCommit after this returns
///
/// This delegate only performs the insert - it does NOT touch undo history.
pub fn perform_ime_commit_insert(
    document_content: &mut String,
    selection: &mut Selection,
    cursor: &mut TextCursor,
    boundaries: &[ClusterBoundary],
    commit_text: &str,
) {
    apply_insert_op(document_content, selection, cursor, boundaries, commit_text);

    debug_assert_cursor_in_bounds(cursor, document_content.len());
    debug_assert_selection_in_bounds(selection, document_content.len());
    debug_assert_cursor_selection_coherent(cursor, selection);
}

/// Discard the saved IME snapshot and resume history recording.
pub fn handle_ime_cancel(ime_snapshot: &mut Option<EditSnapshot>, undo_history: &mut UndoHistory) {
    *ime_snapshot = None;
    undo_history.resume();
}

// ============================================================================
// Select All
// ============================================================================

/// Select `0..text_len` and place the cursor at `text_len`.
///
/// Supply the document length in bytes. This updates only the cursor position
/// and the selection endpoints.
pub fn select_all(cursor: &mut TextCursor, selection: &mut Selection, text_len: usize) {
    selection.anchor = 0;
    selection.head = text_len;
    cursor.pos = text_len;

    debug_assert_cursor_in_bounds(cursor, text_len);
    debug_assert_selection_in_bounds(selection, text_len);
    debug_assert_cursor_selection_coherent(cursor, selection);
}
