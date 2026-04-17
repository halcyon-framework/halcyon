//! SPEC-HAL-056: Platform Clipboard Abstraction
//!
//! Provides cross-platform clipboard access for copy/paste operations.
//! Uses arboard for the underlying implementation.

use arboard::Clipboard as ArboardClipboard;

/// Platform clipboard handle.
///
/// Wraps the OS clipboard API for text copy/paste operations.
/// Thread-local due to arboard requirements on some platforms.
pub struct Clipboard {
    inner: ArboardClipboard,
}

impl Clipboard {
    /// Create a new clipboard handle.
    ///
    /// Returns None if clipboard access is unavailable (e.g., no display server).
    pub fn new() -> Option<Self> {
        ArboardClipboard::new().ok().map(|inner| Self { inner })
    }

    /// Get text from the clipboard.
    ///
    /// Returns None if clipboard is empty or contains non-text data.
    pub fn get_text(&mut self) -> Option<String> {
        self.inner.get_text().ok()
    }

    /// Set text to the clipboard.
    ///
    /// Returns true if successful, false otherwise.
    pub fn set_text(&mut self, text: &str) -> bool {
        self.inner.set_text(text.to_string()).is_ok()
    }
}

impl std::fmt::Debug for Clipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Clipboard").finish_non_exhaustive()
    }
}
