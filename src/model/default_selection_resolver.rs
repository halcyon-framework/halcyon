//! Baseline ordered text-matching policy for selection commits.
//!
//! [`DefaultSelectionResolver`] branches on the explicit commit source, applying Rust
//! Unicode lowercasing for exact/prefix matching and optionally copying original custom
//! text. This is replaceable adapter policy; controls retain their existing decision
//! continuations and UI ownership.

use super::selection_resolver::{CommitSource, CommittedValue, OptionEntry, OptionId, RejectionReason, ResolverDecision, ResolverInput, SelectionResolver};

// Matching names retain compatibility; their operation is Unicode lowercasing.

/// Controls matching of typed input against labels after Rust Unicode `to_lowercase`.
///
/// The compatibility names do not imply full Unicode case folding. Neither policy trims,
/// normalizes canonically, uses locale rules, ranks fuzzily or rejects duplicate matches;
/// the first matching option in supplied order wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchingPolicy {
    /// Requires equality of the lowercased whole input and candidate label.
    PolicyCaseFoldExact,
    /// Requires the lowercased label to start with the lowercased input.
    PolicyCaseFoldPrefix,
}

// Raw configuration, two presets and ordered baseline resolution.

/// A configurable baseline resolver with explicit-source precedence.
///
/// Its public fields are raw policy choices. Selection commits use only the supplied
/// highlight; typed confirmation uses ordered lowercase matching before an optional
/// custom-value fallback. Strict/default and permissive are convenience presets, not
/// an automatically preferred application policy.
pub struct DefaultSelectionResolver {
    /// Allows copying original unmatched InputConfirm text into a custom value; Selection ignores it.
    pub allow_custom_values: bool,
    /// Matching rule for InputConfirm text; Selection ignores it.
    pub matching:            MatchingPolicy,
}

impl DefaultSelectionResolver {
    /// Returns lowercase equality matching with custom values disallowed.
    pub fn strict() -> Self {
        Self {
            allow_custom_values: false,
            matching:            MatchingPolicy::PolicyCaseFoldExact,
        }
    }

    /// Returns lowercase prefix matching with custom values allowed.
    pub fn permissive() -> Self {
        Self {
            allow_custom_values: true,
            matching:            MatchingPolicy::PolicyCaseFoldPrefix,
        }
    }

    // Allocate lowercase comparison strings and retain the first match in the supplied order.
    fn find_match(&self, text: &str, options: &[OptionEntry<'_>]) -> Option<OptionId> {
        let text_lower = text.to_lowercase();

        match self.matching {
            MatchingPolicy::PolicyCaseFoldExact => options.iter().find(|o| o.label.to_lowercase() == text_lower).map(|o| o.id),
            MatchingPolicy::PolicyCaseFoldPrefix => options.iter().find(|o| o.label.to_lowercase().starts_with(&text_lower)).map(|o| o.id),
        }
    }
}

impl Default for DefaultSelectionResolver {
    /// Returns [`Self::strict`].
    fn default() -> Self {
        Self::strict()
    }
}

impl SelectionResolver for DefaultSelectionResolver {
    /// Resolves solely by the explicit commit source and current policy.
    ///
    /// Selection commits any supplied highlighted ID verbatim, without membership validation
    /// or consulting text, options, matching or custom-value policy; no highlight rejects with
    /// `NoMatch`. InputConfirm ignores the highlight and rejects `None` or exactly empty text
    /// with `EmptyInput`. It then takes the first configured match, otherwise copies the
    /// original unnormalized text when custom values are allowed or rejects with `NoMatch`.
    /// Whitespace-only text is not automatically empty.
    ///
    /// The result is passive decision data; this method neither commits application state
    /// nor applies the consumer's UI continuation.
    fn resolve(&self, input: &ResolverInput<'_>) -> ResolverDecision {
        match input.commit_source {
            CommitSource::Selection => match input.highlighted_id {
                Some(id) => ResolverDecision::Commit(CommittedValue::ExistingOption(id)),
                None => ResolverDecision::Reject(RejectionReason::NoMatch),
            },
            CommitSource::InputConfirm => {
                let text = match input.input_text {
                    Some(t) if !t.is_empty() => t,
                    _ => return ResolverDecision::Reject(RejectionReason::EmptyInput),
                };

                if let Some(matched_id) = self.find_match(text, input.options) {
                    return ResolverDecision::Commit(CommittedValue::ExistingOption(matched_id));
                }

                if self.allow_custom_values {
                    ResolverDecision::Commit(CommittedValue::CustomValue(text.to_string()))
                } else {
                    ResolverDecision::Reject(RejectionReason::NoMatch)
                }
            }
        }
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::selection_resolver::ResolverHandle;

    fn test_options() -> Vec<(OptionId, String)> {
        vec![
            (OptionId::from_raw(1), "Apple".to_string()),
            (OptionId::from_raw(2), "Banana".to_string()),
            (OptionId::from_raw(3), "Cherry".to_string()),
        ]
    }

    fn entries_from(backing: &[(OptionId, String)]) -> Vec<OptionEntry<'_>> {
        backing.iter().map(|(id, label)| OptionEntry { id: *id, label }).collect()
    }

    #[test]
    fn test_selection_commit_with_highlighted() {
        let resolver = DefaultSelectionResolver::strict();
        let backing = test_options();
        let entries = entries_from(&backing);
        let input = ResolverInput {
            input_text:     None,
            highlighted_id: Some(OptionId::from_raw(2)),
            commit_source:  CommitSource::Selection,
            options:        &entries,
        };
        let decision = resolver.resolve(&input);
        assert_eq!(decision, ResolverDecision::Commit(CommittedValue::ExistingOption(OptionId::from_raw(2))));
    }

    #[test]
    fn test_selection_commit_without_highlighted() {
        let resolver = DefaultSelectionResolver::strict();
        let backing = test_options();
        let entries = entries_from(&backing);
        let input = ResolverInput {
            input_text:     None,
            highlighted_id: None,
            commit_source:  CommitSource::Selection,
            options:        &entries,
        };
        let decision = resolver.resolve(&input);
        assert_eq!(decision, ResolverDecision::Reject(RejectionReason::NoMatch));
    }

    #[test]
    fn test_input_confirm_exact_match() {
        let resolver = DefaultSelectionResolver::strict();
        let backing = test_options();
        let entries = entries_from(&backing);
        let input = ResolverInput {
            input_text:     Some("Banana"),
            highlighted_id: None,
            commit_source:  CommitSource::InputConfirm,
            options:        &entries,
        };
        let decision = resolver.resolve(&input);
        assert_eq!(decision, ResolverDecision::Commit(CommittedValue::ExistingOption(OptionId::from_raw(2))));
    }

    #[test]
    fn test_input_confirm_case_insensitive() {
        let resolver = DefaultSelectionResolver::strict();
        let backing = test_options();
        let entries = entries_from(&backing);
        let input = ResolverInput {
            input_text:     Some("APPLE"),
            highlighted_id: None,
            commit_source:  CommitSource::InputConfirm,
            options:        &entries,
        };
        let decision = resolver.resolve(&input);
        assert_eq!(decision, ResolverDecision::Commit(CommittedValue::ExistingOption(OptionId::from_raw(1))));
    }

    #[test]
    fn test_input_confirm_no_match_custom_disallowed() {
        let resolver = DefaultSelectionResolver::strict();
        let backing = test_options();
        let entries = entries_from(&backing);
        let input = ResolverInput {
            input_text:     Some("Mango"),
            highlighted_id: None,
            commit_source:  CommitSource::InputConfirm,
            options:        &entries,
        };
        let decision = resolver.resolve(&input);
        assert_eq!(decision, ResolverDecision::Reject(RejectionReason::NoMatch));
    }

    #[test]
    fn test_input_confirm_no_match_custom_allowed() {
        let resolver = DefaultSelectionResolver::permissive();
        let backing = test_options();
        let entries = entries_from(&backing);
        let input = ResolverInput {
            input_text:     Some("Mango"),
            highlighted_id: None,
            commit_source:  CommitSource::InputConfirm,
            options:        &entries,
        };
        let decision = resolver.resolve(&input);
        assert_eq!(decision, ResolverDecision::Commit(CommittedValue::CustomValue("Mango".to_string())));
    }

    #[test]
    fn test_input_confirm_empty() {
        let resolver = DefaultSelectionResolver::strict();
        let backing = test_options();
        let entries = entries_from(&backing);
        let input = ResolverInput {
            input_text:     Some(""),
            highlighted_id: None,
            commit_source:  CommitSource::InputConfirm,
            options:        &entries,
        };
        let decision = resolver.resolve(&input);
        assert_eq!(decision, ResolverDecision::Reject(RejectionReason::EmptyInput));
    }

    #[test]
    fn test_input_confirm_none_input() {
        let resolver = DefaultSelectionResolver::strict();
        let backing = test_options();
        let entries = entries_from(&backing);
        let input = ResolverInput {
            input_text:     None,
            highlighted_id: None,
            commit_source:  CommitSource::InputConfirm,
            options:        &entries,
        };
        let decision = resolver.resolve(&input);
        assert_eq!(decision, ResolverDecision::Reject(RejectionReason::EmptyInput));
    }

    #[test]
    fn test_prefix_policy_match() {
        let resolver = DefaultSelectionResolver::permissive();
        let backing = test_options();
        let entries = entries_from(&backing);
        let input = ResolverInput {
            input_text:     Some("App"),
            highlighted_id: None,
            commit_source:  CommitSource::InputConfirm,
            options:        &entries,
        };
        let decision = resolver.resolve(&input);
        assert_eq!(decision, ResolverDecision::Commit(CommittedValue::ExistingOption(OptionId::from_raw(1))));
    }

    #[test]
    fn test_prefix_policy_no_match() {
        let resolver = DefaultSelectionResolver {
            allow_custom_values: false,
            matching:            MatchingPolicy::PolicyCaseFoldPrefix,
        };
        let backing = test_options();
        let entries = entries_from(&backing);
        let input = ResolverInput {
            input_text:     Some("xyz"),
            highlighted_id: None,
            commit_source:  CommitSource::InputConfirm,
            options:        &entries,
        };
        let decision = resolver.resolve(&input);
        assert_eq!(decision, ResolverDecision::Reject(RejectionReason::NoMatch));
    }

    #[test]
    fn test_resolver_handle_opacity() {
        let resolver = DefaultSelectionResolver::strict();
        let handle = ResolverHandle::new(resolver);
        let backing = test_options();
        let entries = entries_from(&backing);
        let input = ResolverInput {
            input_text:     Some("Cherry"),
            highlighted_id: None,
            commit_source:  CommitSource::InputConfirm,
            options:        &entries,
        };
        let decision = handle.resolve(&input);
        assert_eq!(decision, ResolverDecision::Commit(CommittedValue::ExistingOption(OptionId::from_raw(3))));
    }

    #[test]
    fn test_determinism() {
        let resolver = DefaultSelectionResolver::strict();
        let backing = test_options();
        let entries = entries_from(&backing);
        let input = ResolverInput {
            input_text:     Some("Banana"),
            highlighted_id: Some(OptionId::from_raw(1)),
            commit_source:  CommitSource::InputConfirm,
            options:        &entries,
        };
        let decision1 = resolver.resolve(&input);
        let decision2 = resolver.resolve(&input);
        assert_eq!(decision1, decision2);
    }
}
