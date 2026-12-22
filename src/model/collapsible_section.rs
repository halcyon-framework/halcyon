//! Explicit one-boolean section expansion state.
//!
//! Binding SPEC-HAL-215 defines [`CollapsibleSection`] as an application-layer
//! controller. Callers read the flag to wire header display and content/layout
//! participation explicitly. Its methods operate on that flag immediately; input,
//! widget construction, tree notification, animation and viewport coordination
//! remain outside this type.

/// Plain expanded/collapsed controller governed by Binding SPEC-HAL-215.
///
/// Owns exactly one boolean. Application code reads [`Self::is_expanded`] to
/// decide whether its content participates in layout and to synchronize an
/// external header. This type owns neither header nor content and does not infer
/// visibility from a widget tree, coordinate siblings or schedule UI work.
pub struct CollapsibleSection {
    /// Explicit expansion choice; the caller publishes its visible consequences.
    expanded: bool,
}

impl CollapsibleSection {
    /// Stores the supplied initial expansion choice unchanged.
    ///
    /// The caller must choose the boolean explicitly. Construction creates no
    /// header, content, automatic binding or tree notification.
    pub fn new(expanded: bool) -> Self {
        Self { expanded }
    }

    /// Returns the stored choice without querying widget visibility or layout.
    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    /// Directly assigns the supplied choice, including an equal value.
    ///
    /// This performs no equality gate, callback or tree invalidation. The caller
    /// explicitly applies any resulting header/content changes and UI demand.
    pub fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
    }

    /// Immediately negates the currently stored expansion choice.
    ///
    /// This changes only the boolean; it does not animate, request a frame,
    /// handle input or change other sections.
    pub fn toggle(&mut self) {
        self.expanded = !self.expanded;
    }
}
