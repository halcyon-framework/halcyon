//! SPEC-HAL-052 Consumer: Simple UTF-8 Text Document
//!
//! A minimal text buffer for the TextEdit widget.
//! Stores UTF-8 text with change tracking for layout invalidation.

/// An owned UTF-8 `String` with an explicit version counter.
///
/// Positions and ranges use byte offsets. Callers decide how to use the
/// counter for cache and layout invalidation.
#[derive(Debug, Clone)]
pub struct TextDocument {
    content: String,
    version: u64,
}

impl TextDocument {
    /// Create an empty document at version zero.
    pub fn new() -> Self {
        Self {
            content: String::new(),
            version: 0,
        }
    }

    /// Create a document with the supplied text and version zero.
    pub fn with_text(text: impl Into<String>) -> Self {
        Self {
            content: text.into(),
            version: 0,
        }
    }

    /// Get the text content.
    pub fn text(&self) -> &str {
        &self.content
    }

    /// Return the stored version counter.
    ///
    /// The counter also advances for operations such as setting identical text.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Get the length of the document in bytes.
    pub fn len(&self) -> usize {
        self.content.len()
    }

    /// Check if the document is empty.
    pub fn is_empty(&self) -> bool {
        self.content.is_empty()
    }

    /// Replace the entire string and increment the version, even when the
    /// supplied text matches the current text.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.content = text.into();
        self.version += 1;
    }

    /// Empty the string and increment the version, even if it is already empty.
    pub fn clear(&mut self) {
        self.content.clear();
        self.version += 1;
    }

    /// Insert text at byte offset `pos` and increment the version.
    ///
    /// An empty insertion at a valid offset also increments the version.
    ///
    /// # Panics
    ///
    /// Panics if `pos` exceeds the byte length or falls inside a UTF-8 character.
    pub fn insert(&mut self, pos: usize, text: &str) {
        self.content.insert_str(pos, text);
        self.version += 1;
    }

    /// Delete the half-open byte range `start..end` and increment the version
    /// when `start < end` and `end <= self.len()`. Other ranges are no-ops.
    ///
    /// # Panics
    ///
    /// Panics if either endpoint of a range that passes those checks is inside
    /// a UTF-8 character.
    pub fn delete(&mut self, start: usize, end: usize) {
        if start < end && end <= self.content.len() {
            self.content.replace_range(start..end, "");
            self.version += 1;
        }
    }

    /// Replace the half-open byte range `start..end` with `text` and increment
    /// the version when `start <= end` and `end <= self.len()`. Other ranges
    /// are no-ops.
    ///
    /// An empty range at a character boundary inserts at that offset. Replacing
    /// with identical bytes also increments the version.
    ///
    /// # Panics
    ///
    /// Panics if either endpoint of a range that passes those checks is inside
    /// a UTF-8 character.
    pub fn replace(&mut self, start: usize, end: usize, text: &str) {
        if start <= end && end <= self.content.len() {
            self.content.replace_range(start..end, text);
            self.version += 1;
        }
    }

    /// Borrow the underlying `String` mutably with caller-managed version tracking.
    ///
    /// Call [`Self::mark_modified`] after changing the string through this borrow.
    pub fn content_mut(&mut self) -> &mut String {
        &mut self.content
    }

    /// Increment the version counter unconditionally.
    ///
    /// Call this after changing text through [`Self::content_mut`].
    pub fn mark_modified(&mut self) {
        self.version += 1;
    }
}

impl Default for TextDocument {
    fn default() -> Self {
        Self::new()
    }
}

impl From<String> for TextDocument {
    fn from(s: String) -> Self {
        Self::with_text(s)
    }
}

impl From<&str> for TextDocument {
    fn from(s: &str) -> Self {
        Self::with_text(s)
    }
}
