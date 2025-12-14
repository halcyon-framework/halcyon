// RFC-HAL-109 Stage F: Shared editing logic for TextField and TextArea
//
// This module contains delegate functions that implement common editing
// behavior. INV-F.D1 requires all state to be passed explicitly.
// INV-F.D2 requires delegates to consume policy values, not decide behavior.

use std::cell::Cell;

use crate::core::editing::{
    ClusterBoundary, Selection, TextCursor, TextEditOp, apply_edit_op, apply_insert_op, move_end,
    move_end_select, move_home, move_home_select, move_left_collapse, move_left_select,
    move_right_collapse, move_right_select, move_word_left, move_word_left_select, move_word_right,
    move_word_right_select,
};
use crate::core::editing_history::{EditKind, EditSnapshot, UndoHistory};
use crate::core::event::Modifiers;

// ============================================================================
// Caret Blink
// ============================================================================

/// Update caret blink state based on elapsed time.
pub fn update_caret_blink(
    focused: bool,
    last_blink_ms: &Cell<u64>,
    caret_visible: &Cell<bool>,
    now_ms: u64,
    blink_interval_ms: u64,
) {
    if !focused {
        return;
    }
    let last_ms = last_blink_ms.get();
    if now_ms.saturating_sub(last_ms) >= blink_interval_ms {
        caret_visible.set(!caret_visible.get());
        last_blink_ms.set(now_ms);
    }
}

/// Reset caret to visible state.
pub fn reset_caret_blink(last_blink_ms: &Cell<u64>, caret_visible: &Cell<bool>, now_ms: u64) {
    caret_visible.set(true);
    last_blink_ms.set(now_ms);
}

// ============================================================================
// Undo/Redo Pipeline
// ============================================================================

/// Capture current editing state as a snapshot.
pub fn capture_snapshot(text: &str, cursor: &TextCursor, selection: &Selection) -> EditSnapshot {
    EditSnapshot::capture(text, cursor, selection)
}

/// Record an edit in undo history.
/// Call AFTER the mutation is complete, passing the before snapshot.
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

/// Perform undo operation.
/// Returns true if undo was performed.
/// Caller must call mark_modified(), invalidate_layout(), reset_caret_blink().
pub fn perform_undo(
    ime_snapshot: &mut Option<EditSnapshot>,
    undo_history: &mut UndoHistory,
    document_content: &mut String,
    cursor: &mut TextCursor,
    selection: &mut Selection,
    layout_dirty: &Cell<bool>,
) -> bool {
    // Clear IME composition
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

/// Perform redo operation.
/// Returns true if redo was performed.
/// Caller must call mark_modified(), invalidate_layout(), reset_caret_blink().
pub fn perform_redo(
    ime_snapshot: &mut Option<EditSnapshot>,
    undo_history: &mut UndoHistory,
    document_content: &mut String,
    cursor: &mut TextCursor,
    selection: &mut Selection,
    layout_dirty: &Cell<bool>,
) -> bool {
    // Clear IME composition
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

/// Handle Left arrow key with all modifier combinations.
pub fn handle_left_key(
    cursor: &mut TextCursor,
    selection: &mut Selection,
    boundaries: &[ClusterBoundary],
    text: &str,
    modifiers: &Modifiers,
) {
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
}

/// Handle Right arrow key with all modifier combinations.
pub fn handle_right_key(
    cursor: &mut TextCursor,
    selection: &mut Selection,
    boundaries: &[ClusterBoundary],
    text: &str,
    modifiers: &Modifiers,
) {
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
}

/// Handle Home key with shift modifier.
pub fn handle_home_key(
    cursor: &mut TextCursor,
    selection: &mut Selection,
    boundaries: &[ClusterBoundary],
    shift: bool,
) {
    if shift {
        move_home_select(cursor, selection, boundaries);
    } else {
        move_home(cursor, selection, boundaries);
    }
}

/// Handle End key with shift modifier.
pub fn handle_end_key(
    cursor: &mut TextCursor,
    selection: &mut Selection,
    boundaries: &[ClusterBoundary],
    shift: bool,
) {
    if shift {
        move_end_select(cursor, selection, boundaries);
    } else {
        move_end(cursor, selection, boundaries);
    }
}

// ============================================================================
// Clipboard Operations
// ============================================================================

/// Get selected text for copy operation.
/// Returns None if no selection.
pub fn get_selection_text<'a>(text: &'a str, selection: &Selection) -> Option<&'a str> {
    if selection.anchor == selection.head {
        return None;
    }
    let sel_start = selection.anchor.min(selection.head);
    let sel_end = selection.anchor.max(selection.head);
    text.get(sel_start..sel_end)
}

/// Perform cut operation - delete selection.
/// Call AFTER copying to clipboard.
/// Caller must record edit with EditKind::Cut.
pub fn perform_cut(
    document_content: &mut String,
    selection: &mut Selection,
    cursor: &mut TextCursor,
    boundaries: &[ClusterBoundary],
) {
    apply_edit_op(
        document_content,
        selection,
        cursor,
        boundaries,
        TextEditOp::Delete,
    );
}

/// Normalize clipboard text for single-line paste.
pub fn normalize_paste_newlines(mut text: String) -> String {
    text = text.replace("\r\n", "\n");
    text = text.replace('\r', "\n");
    text = text.replace('\n', " ");
    text
}

/// Perform paste insertion.
/// Caller must record edit with EditKind::Paste.
pub fn perform_paste(
    document_content: &mut String,
    selection: &mut Selection,
    cursor: &mut TextCursor,
    boundaries: &[ClusterBoundary],
    text: &str,
) {
    apply_insert_op(document_content, selection, cursor, boundaries, text);
}

// ============================================================================
// Text Insertion
// ============================================================================

/// Perform text insertion.
/// Caller must record edit.
pub fn perform_text_insert(
    document_content: &mut String,
    selection: &mut Selection,
    cursor: &mut TextCursor,
    boundaries: &[ClusterBoundary],
    text: &str,
) {
    apply_insert_op(document_content, selection, cursor, boundaries, text);
}

/// Determine edit kind for text insertion based on selection state.
pub fn edit_kind_for_insert(selection: &Selection) -> EditKind {
    if selection.anchor != selection.head {
        EditKind::SelectionDelete
    } else {
        EditKind::Insert
    }
}

/// Determine edit kind for backspace based on selection state.
pub fn edit_kind_for_backspace(selection: &Selection) -> EditKind {
    if selection.anchor != selection.head {
        EditKind::SelectionDelete
    } else {
        EditKind::Backspace
    }
}

/// Determine edit kind for delete based on selection state.
pub fn edit_kind_for_delete(selection: &Selection) -> EditKind {
    if selection.anchor != selection.head {
        EditKind::SelectionDelete
    } else {
        EditKind::Delete
    }
}

/// Perform backspace operation.
/// Caller must record edit.
pub fn perform_backspace(
    document_content: &mut String,
    selection: &mut Selection,
    cursor: &mut TextCursor,
    boundaries: &[ClusterBoundary],
) {
    apply_edit_op(
        document_content,
        selection,
        cursor,
        boundaries,
        TextEditOp::Backspace,
    );
}

/// Perform delete operation.
/// Caller must record edit.
pub fn perform_delete(
    document_content: &mut String,
    selection: &mut Selection,
    cursor: &mut TextCursor,
    boundaries: &[ClusterBoundary],
) {
    apply_edit_op(
        document_content,
        selection,
        cursor,
        boundaries,
        TextEditOp::Delete,
    );
}

// ============================================================================
// IME Handling
// ============================================================================

/// Handle IME PreEdit event.
/// Returns true if composition was just started (for first preedit only).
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

/// Handle IME Commit event.
/// Returns the before snapshot for edit recording.
/// Caller must record edit with EditKind::ImeCommit.
pub fn handle_ime_commit(
    ime_snapshot: &mut Option<EditSnapshot>,
    undo_history: &mut UndoHistory,
    document_content: &mut String,
    selection: &mut Selection,
    cursor: &mut TextCursor,
    boundaries: &[ClusterBoundary],
    current_text: &str,
    commit_text: &str,
) -> EditSnapshot {
    undo_history.resume();
    let before = ime_snapshot
        .take()
        .unwrap_or_else(|| EditSnapshot::capture(current_text, cursor, selection));
    apply_insert_op(document_content, selection, cursor, boundaries, commit_text);
    before
}

/// Handle IME Cancel event.
pub fn handle_ime_cancel(ime_snapshot: &mut Option<EditSnapshot>, undo_history: &mut UndoHistory) {
    *ime_snapshot = None;
    undo_history.resume();
}

// ============================================================================
// Select All
// ============================================================================

/// Select all text in document.
pub fn select_all(cursor: &mut TextCursor, selection: &mut Selection, text_len: usize) {
    selection.anchor = 0;
    selection.head = text_len;
    cursor.pos = text_len;
}
