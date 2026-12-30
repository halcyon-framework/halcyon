//! Provider value identity for the existing resident Choice editor owner.

use super::*;

impl ComboBox {
    /// Pair ordered labels and committed values once, refusing stale slot identities.
    pub(super) fn cell_value_projection(&self) -> Option<impl ExactSizeIterator<Item = Option<(OptionId, &str, &str)>>> {
        let mapped = !self.option_values.is_empty();
        if mapped && self.option_values.len() != self.snapshot.items.len() {
            return None;
        }

        let mut values = self.option_values.iter();
        Some(self.snapshot.items.iter().map(move |(id, label)| {
            let value = if mapped {
                let (value_id, value) = values.next()?;
                if value_id != id {
                    return None;
                }
                value.as_str()
            } else {
                ""
            };

            Some((*id, label.as_str(), if value.is_empty() { label.as_str() } else { value }))
        }))
    }

    /// Resolve the model value through the offer's committed-value mapping only.
    pub(crate) fn cell_value_identity(&self, value: &str) -> Option<OptionId> {
        let mut identity = None;
        let mut ambiguous = false;
        for row in self.cell_value_projection()? {
            let (id, _, committed) = row?;
            if committed == value {
                ambiguous |= identity.replace(id).is_some();
            }
        }

        if ambiguous { None } else { identity }
    }

    /// Bind an authoritative cell projection only after the owner applied its observation.
    pub(crate) fn composite_bind_cell_value(&mut self, value: &str, reply: &CompositeEditReply) -> Result<bool, CompositeEditOutcome> {
        if self.text_input_enabled || !self.composite_observe(reply) {
            return Err(CompositeEditOutcome::Unavailable);
        }

        let revision = self.text_field.snapshot.as_ref().ok_or(CompositeEditOutcome::Unavailable)?.revision;
        let identity = self.cell_value_identity(value);
        let unchanged = match (self.host_selected_option, identity) {
            (Some(HostSelectedOption::Observed(current, seen)), Some(id)) => current == id && seen == revision,
            (None, None) => true,
            _ => false,
        };
        self.host_selected_option = identity.map(|id| HostSelectedOption::Observed(id, revision));

        Ok(!unchanged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::cell_source::ComboBoxCellEditorSpec;

    #[test]
    fn hal201_cell_projection_canonical_replacement_checks_each_position_and_label_fallback() {
        let spec = ComboBoxCellEditorSpec {
            current_value: "value:b".into(),
            options:       vec![("Display A".into(), "value:a".into()), ("Display B".into(), "value:b".into())],
        };
        let mut combo = ComboBox::simple_with_values(spec.options.clone());
        assert_eq!(combo.cell_value_identity("value:b"), Some(OptionId::from_raw(1)));
        assert!(!combo.composite_sync_options(&spec));

        // Ordinary projection replacement can leave the prior value order behind.
        combo.set_options_with_values(&[(OptionId::from_raw(1), "Display B", "value:b"), (OptionId::from_raw(0), "Display A", "value:a")]);
        combo.set_options(&[(OptionId::from_raw(0), "Display A"), (OptionId::from_raw(1), "Display B")]);
        assert_eq!(combo.cell_value_identity("value:b"), None);
        assert!(combo.composite_sync_options(&spec), "a mismatched slot mapping must take the existing canonical replacement");
        assert_eq!(combo.cell_value_identity("value:b"), Some(OptionId::from_raw(1)));
        assert!(!combo.composite_sync_options(&spec));

        let labels = ComboBoxCellEditorSpec {
            current_value: "Display B".into(),
            options:       vec![("Display A".into(), String::new()), ("Display B".into(), String::new())],
        };
        let mut combo = ComboBox::new(ResolverHandle::new(crate::model::default_selection_resolver::DefaultSelectionResolver::strict()));
        combo.set_options(&[(OptionId::from_raw(0), "Display A"), (OptionId::from_raw(1), "Display B")]);
        assert_eq!(combo.cell_value_identity("Display B"), Some(OptionId::from_raw(1)));
        assert!(!combo.composite_sync_options(&labels), "an absent value mapping uses the existing label fallback");
        combo.set_options_with_values(&[(OptionId::from_raw(0), "Display A", ""), (OptionId::from_raw(1), "Display B", "")]);
        assert_eq!(combo.cell_value_identity("Display B"), Some(OptionId::from_raw(1)));
        assert!(!combo.composite_sync_options(&labels), "an empty mapped value uses the same fallback");
        assert_eq!(combo.cell_value_identity("missing"), None);
    }
}
