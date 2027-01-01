use super::*;
use crate::engines::cell_source::{TextAffixes, TextCellEdit, TextCellEditorSpec, TextCellEditorSync};
use std::cell::Cell;

struct Legacy {
    text_calls: Cell<usize>,
}

impl CellEditorFactory for Legacy {
    fn create_text_editor(&self, spec: &TextCellEditorSpec, key: (u64, ColumnId), sink: Box<dyn Fn(TextCellEdit)>) -> Option<Box<dyn Widget>> {
        self.text_calls.set(self.text_calls.get() + 1);
        DefaultCellEditorFactory.create_text_editor(spec, key, sink)
    }

    fn sync_text_editor(&self, widget: &mut dyn Widget, spec: &TextCellEditorSpec) -> Option<TextCellEditorSync> {
        self.text_calls.set(self.text_calls.get() + 1);
        DefaultCellEditorFactory.sync_text_editor(widget, spec)
    }

    fn create_bool_editor(&self, checked: bool, disabled: bool, key: (u64, ColumnId), sink: Box<dyn Fn(bool)>) -> Box<dyn Widget> {
        DefaultCellEditorFactory.create_bool_editor(checked, disabled, key, sink)
    }

    fn sync_bool_editor(&self, widget: &mut dyn Widget, checked: bool, disabled: bool) {
        DefaultCellEditorFactory.sync_bool_editor(widget, checked, disabled);
    }

    fn create_combo_box_editor(&self, spec: &ComboBoxCellEditorSpec, key: (u64, ColumnId), sink: Box<dyn Fn(String)>) -> Box<dyn Widget> {
        DefaultCellEditorFactory.create_combo_box_editor(spec, key, sink)
    }

    fn sync_combo_box_editor(
        &self,
        owner: &mut crate::core::composite_text_edit::CompositeEditorOwnerContext<'_>,
        target: &crate::core::composite_text_edit::CompositeEditorId,
        spec: ComboBoxCellEditorSpec,
    ) -> crate::core::composite_text_edit::CompositeEditReply {
        DefaultCellEditorFactory.sync_combo_box_editor(owner, target, spec)
    }

    fn create_editor(&self, value: &PropertyValue, key: (u64, ColumnId), sink: Box<dyn Fn(EditExitReason, Option<PropertyValue>)>) -> Box<dyn Widget> {
        DefaultCellEditorFactory.create_editor(value, key, sink)
    }
}

#[test]
fn resident_text_factory_modes_preserve_legacy_text_and_decline_numeric_before_mutation() {
    let spec = TextCellEditorSpec {
        text:                  "3.".into(),
        alignment:             crate::core::paragraph::TextAlign::Right,
        max_len_bytes:         Some(32),
        select_all_on_capture: true,
        validation:            crate::core::theme::ControlValidationState::Neutral,
        pending:               true,
        initial_focus:         false,
    };
    let key = (9007, ColumnId::new());
    let labels = TextAffixes::default();
    let legacy = Legacy { text_calls: Cell::new(0) };
    assert!(
        legacy
            .create_text_editor_with_input_mode(&spec, &labels, TextInputMode::Decimal, key, Box::new(|_| panic!("no construction")))
            .is_none()
    );
    assert_eq!(legacy.text_calls.get(), 0);
    let mut widget = legacy
        .create_text_editor_with_input_mode(&spec, &labels, TextInputMode::Text, key, Box::new(|_| panic!("no projection callback")))
        .unwrap();
    widget.as_any_mut().downcast_mut::<TextField>().unwrap().select_all();
    let before = widget.as_any().downcast_ref::<TextField>().unwrap().selection().clone();

    assert!(
        legacy
            .sync_text_editor_with_input_mode(widget.as_mut(), &spec, &labels, TextInputMode::Integer)
            .is_none()
    );
    assert_eq!(legacy.text_calls.get(), 1);
    assert_eq!(widget.as_any().downcast_ref::<TextField>().unwrap().text(), "3.");
    assert_eq!(widget.as_any().downcast_ref::<TextField>().unwrap().selection(), &before);

    let stock = DefaultCellEditorFactory;
    assert_eq!(stock.sync_text_editor_with_input_mode(widget.as_mut(), &spec, &labels, TextInputMode::Decimal), Some(TextCellEditorSync::default()));
    assert_eq!(widget.as_any().downcast_ref::<TextField>().unwrap().selection(), &before);
    assert_eq!(legacy.sync_text_editor_with_input_mode(widget.as_mut(), &spec, &labels, TextInputMode::Text), Some(TextCellEditorSync::default()));
    assert_eq!(legacy.text_calls.get(), 2);
}

#[test]
fn text_affix_factory_declines_before_mutation_and_stock_clears_in_place() {
    let spec = TextCellEditorSpec {
        text:                  "3.".into(),
        alignment:             crate::core::paragraph::TextAlign::Right,
        max_len_bytes:         Some(32),
        select_all_on_capture: true,
        validation:            crate::core::theme::ControlValidationState::Neutral,
        pending:               true,
        initial_focus:         false,
    };
    let key = (9007, ColumnId::new());
    let pair = TextAffixes::new("≈", "ms").unwrap();
    let legacy = Legacy { text_calls: Cell::new(0) };
    assert!(
        legacy
            .create_text_editor_with_affixes(&spec, &pair, key, Box::new(|_| panic!("construction cannot emit")))
            .is_none()
    );
    assert_eq!(legacy.text_calls.get(), 0);
    let mut old = legacy
        .create_text_editor_with_affixes(&spec, &TextAffixes::default(), key, Box::new(|_| panic!("projection cannot emit")))
        .unwrap();
    assert_eq!(legacy.text_calls.get(), 1);
    assert!(legacy.sync_text_editor_with_affixes(old.as_mut(), &spec, &pair).is_none());
    assert_eq!(legacy.text_calls.get(), 1);

    let stock = DefaultCellEditorFactory;
    let mut widget = stock
        .create_text_editor_with_affixes(&spec, &pair, key, Box::new(|_| panic!("projection cannot edit")))
        .unwrap();
    widget.as_any_mut().downcast_mut::<TextField>().unwrap().select_all();
    let before = widget.as_any().downcast_ref::<TextField>().unwrap().selection().clone();
    let prefix = widget.as_any().downcast_ref::<TextField>().unwrap().affixes().prefix.as_ptr();
    assert_eq!(stock.sync_text_editor_with_affixes(widget.as_mut(), &spec, &pair), Some(TextCellEditorSync::default()));
    assert_eq!(widget.as_any().downcast_ref::<TextField>().unwrap().affixes().prefix.as_ptr(), prefix);
    let invalid = TextAffixes {
        prefix: "valid".into(),
        suffix: "\u{2028}".into(),
    };
    let mut different = spec.clone();
    different.text = "different".into();
    assert!(stock.sync_text_editor_with_affixes(widget.as_mut(), &different, &invalid).is_none());
    let field = widget.as_any().downcast_ref::<TextField>().unwrap();
    assert_eq!(field.text(), "3.");
    assert_eq!(field.selection(), &before);
    assert_eq!(field.affixes(), &pair);
    let cleared = stock.sync_text_editor_with_affixes(widget.as_mut(), &spec, &TextAffixes::default()).unwrap();
    assert!(cleared.layout && cleared.paint);
    assert!(widget.as_any().downcast_ref::<TextField>().unwrap().affixes().is_empty());
    assert_eq!(widget.as_any().downcast_ref::<TextField>().unwrap().selection(), &before);
    assert_eq!(stock.sync_text_editor_with_affixes(widget.as_mut(), &spec, &TextAffixes::default()), Some(TextCellEditorSync::default()));
}
