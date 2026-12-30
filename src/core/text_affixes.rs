//! Passive single-line text values and HAL-101 content validation.
//! These labels own no widget, document, geometry or cell-source behavior.

/// Optional leading and trailing display text, independent of the editor document.
/// Empty strings have the same presentation as absent labels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextAffixes {
    /// Passive text before the editable viewport.
    pub prefix: String,

    /// Passive text after the editable viewport.
    pub suffix: String,
}

/// Refusal of multiline or control content in an authored affix pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAffixError {
    /// The leading label is not a single passive line.
    Prefix,

    /// The trailing label is not a single passive line.
    Suffix,
}

impl std::fmt::Display for TextAffixError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Prefix => "TextField prefix must contain single-line display text",
            Self::Suffix => "TextField suffix must contain single-line display text",
        })
    }
}

impl std::error::Error for TextAffixError {}

impl TextAffixes {
    /// Constructs and validates a complete pair. Empty text omits that label.
    pub fn new(prefix: impl Into<String>, suffix: impl Into<String>) -> Result<Self, TextAffixError> {
        let pair = Self {
            prefix: prefix.into(),
            suffix: suffix.into(),
        };
        pair.validate()?;

        Ok(pair)
    }

    /// Validates both labels without changing them or an installed presentation.
    pub fn validate(&self) -> Result<(), TextAffixError> {
        let invalid = |text: &str| text.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'));

        if invalid(&self.prefix) {
            return Err(TextAffixError::Prefix);
        }

        if invalid(&self.suffix) {
            return Err(TextAffixError::Suffix);
        }

        Ok(())
    }

    /// Whether neither label reserves any display space.
    pub fn is_empty(&self) -> bool {
        self.prefix.is_empty() && self.suffix.is_empty()
    }
}
