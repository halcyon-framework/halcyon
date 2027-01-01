// Default widget-tier cell editors under SPEC-HAL-260A §6.3.
// Construction wires callbacks to the consumer's value/exit sinks; mounting,
// focus, Capture and source writes remain separate owner operations.
// Bool uses its resident Checkbox lane. General editor construction supports
// text/numeric, Choice, Color and optional shortcut values. Clearing a shortcut
// commits KeyBinding(None); cancellation reports Cancel without a value.

use std::rc::Rc;

#[cfg(test)]
mod text_affix_tests;

use crate::{
    core::{paint::Color, text_edit_policy::TextInputMode, widget::Widget},
    model::{
        default_selection_resolver::DefaultSelectionResolver,
        selection_resolver::{CommittedValue, OptionId, ResolverHandle},
        tabular::column::ColumnId,
    },
    runtime::actions::Shortcut,
    widgets::{checkbox::Checkbox, color_picker_field::ColorPickerField, combo_box::ComboBox, keybind_editor::KeybindEditor, text_field::TextField},
};

use crate::engines::cell_source::{CellEditorFactory, ComboBoxCellEditorSpec, DateTimeCellEditorSpec, EditExitReason, PropertyValue};

// Stateless default mapping; other CellEditorFactory implementations may choose differently.
pub(crate) struct DefaultCellEditorFactory;

// Concrete Bool observation stays with its factory; synchronization remains the
// existing silent operation and unknown widget families retain Layout ownership.
pub(crate) fn sync_listview_bool_editor(factory: &dyn CellEditorFactory, widget: &mut dyn Widget, checked: bool, disabled: bool) -> Option<bool> {
    let before = widget
        .as_any()
        .downcast_ref::<Checkbox>()
        .map(|checkbox| (checkbox.is_checked(), checkbox.is_disabled()))?;
    factory.sync_bool_editor(widget, checked, disabled);
    let after = widget
        .as_any()
        .downcast_ref::<Checkbox>()
        .map(|checkbox| (checkbox.is_checked(), checkbox.is_disabled()))?;

    Some(before != after)
}

// HAL391's current closed visual-facts family. Unknown widgets, including
// KeybindEditor, return None without acquiring a cell surface.
pub(crate) fn cell_editor_visual_facts(widget: &dyn Widget) -> Option<crate::core::appearance::CellEditorVisualFacts> {
    let widget = widget.as_any();
    if let Some(field) = widget.downcast_ref::<TextField>() {
        Some(field.cell_editor_visual_facts())
    } else if let Some(combo) = widget.downcast_ref::<ComboBox>() {
        Some(combo.cell_editor_visual_facts())
    } else if let Some(spin) = widget.downcast_ref::<crate::widgets::spin_box::SpinBox>() {
        Some(spin.cell_editor_visual_facts())
    } else if let Some(field) = widget.downcast_ref::<ColorPickerField>() {
        Some(field.cell_editor_visual_facts())
    } else if let Some(picker) = widget.downcast_ref::<crate::widgets::date_time_picker::DateTimePicker>() {
        Some(picker.cell_editor_visual_facts())
    } else {
        widget.downcast_ref::<Checkbox>().map(Checkbox::cell_editor_visual_facts)
    }
}

impl DefaultCellEditorFactory {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl CellEditorFactory for DefaultCellEditorFactory {
    fn create_text_editor(
        &self,
        spec: &crate::engines::cell_source::TextCellEditorSpec,
        _cell_key: (u64, ColumnId),
        on_edit: Box<dyn Fn(crate::engines::cell_source::TextCellEdit)>,
    ) -> Option<Box<dyn Widget>> {
        use crate::engines::cell_source::TextCellEdit;
        if spec.max_len_bytes.is_some_and(|limit| spec.text.len() > limit) {
            return None;
        }

        let mut field = TextField::new()
            .with_text(&spec.text)
            .with_text_align(spec.alignment)
            .with_max_len(spec.max_len_bytes)
            .with_feedback(spec.validation, spec.pending);
        field.set_select_all_on_capture(spec.select_all_on_capture);
        field.set_start_captured(spec.initial_focus);
        let on_edit: Rc<dyn Fn(TextCellEdit)> = Rc::from(on_edit);
        let changed = on_edit.clone();
        field.set_on_change(move |text| changed(TextCellEdit::Change(text.into())));
        let submitted = on_edit.clone();
        field.set_on_submit(move |text| submitted(TextCellEdit::Submit(text.into())));
        field.set_on_cancel_with_cause(move |cause| {
            if cause == crate::widgets::text_field::TextFieldCancelCause::Escape {
                on_edit(TextCellEdit::Cancel);
            }
        });

        Some(Box::new(field))
    }

    fn sync_text_editor(
        &self,
        widget: &mut dyn Widget,
        spec: &crate::engines::cell_source::TextCellEditorSpec,
    ) -> Option<crate::engines::cell_source::TextCellEditorSync> {
        widget.as_any_mut().downcast_mut::<TextField>()?.sync_text_cell_editor(spec)
    }

    fn create_text_editor_with_affixes(
        &self,
        spec: &crate::engines::cell_source::TextCellEditorSpec,
        affixes: &crate::core::text_affixes::TextAffixes,
        cell_key: (u64, ColumnId),
        on_edit: Box<dyn Fn(crate::engines::cell_source::TextCellEdit)>,
    ) -> Option<Box<dyn Widget>> {
        affixes.validate().ok()?;
        let mut widget = self.create_text_editor(spec, cell_key, on_edit)?;
        widget.as_any_mut().downcast_mut::<TextField>()?.set_affixes(affixes.clone()).ok()?;

        Some(widget)
    }

    fn sync_text_editor_with_affixes(
        &self,
        widget: &mut dyn Widget,
        spec: &crate::engines::cell_source::TextCellEditorSpec,
        affixes: &crate::core::text_affixes::TextAffixes,
    ) -> Option<crate::engines::cell_source::TextCellEditorSync> {
        affixes.validate().ok()?;
        let field = widget.as_any_mut().downcast_mut::<TextField>()?;
        let mut changed = field.sync_text_cell_editor(spec)?;
        let labels_changed = if field.affixes() == affixes { false } else { field.set_affixes(affixes.clone()).ok()? };
        changed.layout |= labels_changed;
        changed.paint |= labels_changed;

        Some(changed)
    }

    fn create_text_editor_with_input_mode(
        &self,
        spec: &crate::engines::cell_source::TextCellEditorSpec,
        affixes: &crate::core::text_affixes::TextAffixes,
        input_mode: TextInputMode,
        cell_key: (u64, ColumnId),
        on_edit: Box<dyn Fn(crate::engines::cell_source::TextCellEdit)>,
    ) -> Option<Box<dyn Widget>> {
        let mut widget = self.create_text_editor_with_affixes(spec, affixes, cell_key, on_edit)?;
        widget.as_any_mut().downcast_mut::<TextField>()?.set_input_mode(input_mode);

        Some(widget)
    }

    fn sync_text_editor_with_input_mode(
        &self,
        widget: &mut dyn Widget,
        spec: &crate::engines::cell_source::TextCellEditorSpec,
        affixes: &crate::core::text_affixes::TextAffixes,
        input_mode: TextInputMode,
    ) -> Option<crate::engines::cell_source::TextCellEditorSync> {
        let changed = self.sync_text_editor_with_affixes(widget, spec, affixes)?;
        widget.as_any_mut().downcast_mut::<TextField>()?.set_input_mode(input_mode);

        Some(changed)
    }

    // Constructor rejection becomes None; successful construction wires typed commit and presentation.
    fn create_date_time_editor(
        &self,
        spec: &DateTimeCellEditorSpec,
        _cell_key: (u64, ColumnId),
        on_commit: Box<dyn Fn(crate::model::date_time::DateTimeSelection)>,
    ) -> Option<Box<dyn Widget>> {
        let mut picker = crate::widgets::date_time_picker::DateTimePicker::new(spec.current_value)
            .ok()?
            .on_commit(on_commit);
        picker.set_cell_presentation(spec.presentation.clone());
        Some(Box::new(picker))
    }

    // Wrong widgets return None. Validate selection before value changes, then synchronize
    // presentation on the successful path and combine the existing change flags.
    fn sync_date_time_editor(
        &self,
        widget: &mut dyn Widget,
        spec: &DateTimeCellEditorSpec,
    ) -> Option<Result<bool, crate::model::date_time::DateTimeSelectionError>> {
        let picker = widget.as_any_mut().downcast_mut::<crate::widgets::date_time_picker::DateTimePicker>()?;

        Some((|| {
            spec.current_value.validate()?;

            let changed = picker.value() != spec.current_value;
            if changed {
                picker.set_value(spec.current_value)?;
            }
            let presentation_changed = picker.set_cell_presentation(spec.presentation.clone());

            Ok(changed || presentation_changed)
        })())
    }

    // Initialize resident Bool state and forward proposed toggles to the supplied sink.
    fn create_bool_editor(&self, checked: bool, disabled: bool, _cell_key: (u64, ColumnId), on_toggle: Box<dyn Fn(bool)>) -> Box<dyn Widget> {
        let mut cb = Checkbox::checked(checked).on_toggle_changed(move |new_val| {
            on_toggle(new_val);
        });
        cb.set_disabled(disabled);
        Box::new(cb)
    }

    // Unknown widgets are ignored; only differing Checkbox facts are forwarded.
    fn sync_bool_editor(&self, widget: &mut dyn Widget, checked: bool, disabled: bool) {
        if let Some(cb) = widget.as_any_mut().downcast_mut::<Checkbox>() {
            if cb.is_checked() != checked {
                cb.set_checked(checked);
            }
            if cb.is_disabled() != disabled {
                cb.set_disabled(disabled);
            }
        }
    }

    // Resident options retain (display label, value) order; construction disables text input.
    fn create_combo_box_editor(&self, spec: &ComboBoxCellEditorSpec, _cell_key: (u64, ColumnId), on_commit: Box<dyn Fn(String)>) -> Box<dyn Widget> {
        let mut cb = ComboBox::simple_with_values(spec.options.clone());
        cb.set_text_input_enabled(false);
        cb.set_display_selection(cb.cell_value_identity(&spec.current_value), spec.current_value.clone())
            .expect("new ComboBox accepts construction props before mounting");
        cb.set_factory_value_callback(on_commit);
        Box::new(cb)
    }

    // Keep synchronization with the opaque target's current composite owner.
    fn sync_combo_box_editor(
        &self,
        owner: &mut crate::core::composite_text_edit::CompositeEditorOwnerContext<'_>,
        target: &crate::core::composite_text_edit::CompositeEditorId,
        spec: ComboBoxCellEditorSpec,
    ) -> crate::core::composite_text_edit::CompositeEditReply {
        owner.sync_combo_box(target, spec)
    }

    // On-demand default mapping. Bool uses the resident lane; Bool, ReadOnly and
    // Badge retain their exact panic paths here. This constructor performs no permission query.
    fn create_editor(&self, value: &PropertyValue, cell_key: (u64, ColumnId), on_exit: Box<dyn Fn(EditExitReason, Option<PropertyValue>)>) -> Box<dyn Widget> {
        // Shared callback ownership lets commit/cancel closures retain the same sink.
        let on_exit: Rc<dyn Fn(EditExitReason, Option<PropertyValue>)> = Rc::from(on_exit);

        match value {
            PropertyValue::String(s) => Box::new(make_text_field(s, cell_key, on_exit)),
            PropertyValue::Integer(n) => Box::new(make_integer_field(*n, cell_key, on_exit)),
            PropertyValue::Float(f) => Box::new(make_float_field(*f, cell_key, on_exit)),
            PropertyValue::Choice { selected, options } => Box::new(make_combo_box(*selected, options.clone(), cell_key, on_exit)),
            PropertyValue::Color(c) => Box::new(make_color_picker_field(*c, cell_key, on_exit)),
            // Preserve Some/None verbatim; clearing is a KeyBinding(None) commit.
            PropertyValue::KeyBinding(s) => Box::new(make_keybind_editor(*s, cell_key, on_exit)),
            PropertyValue::Bool(_) => panic!("Bool is always-mounted; not editor-produced"),
            PropertyValue::ReadOnly(_) => panic!("ReadOnly is non-editable"),
            PropertyValue::Badge(_, _) => panic!("Badge is non-editable"),
        }
    }
}

// Concrete value constructors and their existing callback/parser routes.

// String editing enables select-all on capture. Submit reports Commit/String;
// the cancellation callback reports Cancel without a value.
fn make_text_field(initial: &str, _cell_key: (u64, ColumnId), on_exit: Rc<dyn Fn(EditExitReason, Option<PropertyValue>)>) -> TextField {
    let mut tf = TextField::new().with_text(initial);
    tf.set_select_all_on_capture(true);

    let on_exit_submit = on_exit.clone();
    tf.set_on_submit(move |text: &str| {
        on_exit_submit(EditExitReason::Commit, Some(PropertyValue::String(text.to_string())));
    });
    let on_exit_cancel = on_exit;
    tf.set_on_cancel(move || {
        on_exit_cancel(EditExitReason::Cancel, None);
    });

    tf
}

// Explicit Integer admission; submit still parses trimmed i64.
// Parse failure and the cancellation callback report Cancel without a value.
fn make_integer_field(initial: i64, _cell_key: (u64, ColumnId), on_exit: Rc<dyn Fn(EditExitReason, Option<PropertyValue>)>) -> TextField {
    let mut tf = TextField::new().with_text(format!("{}", initial)).with_input_mode(TextInputMode::Integer);
    tf.set_select_all_on_capture(true);

    let on_exit_submit = on_exit.clone();
    tf.set_on_submit(move |text: &str| match text.trim().parse::<i64>() {
        Ok(v) => on_exit_submit(EditExitReason::Commit, Some(PropertyValue::Integer(v))),
        Err(_) => on_exit_submit(EditExitReason::Cancel, None),
    });
    let on_exit_cancel = on_exit;
    tf.set_on_cancel(move || {
        on_exit_cancel(EditExitReason::Cancel, None);
    });

    tf
}

// Seed the existing display_text, declare Decimal insertion syntax and
// parse trimmed f64 on submit. Parse failure reports Cancel;
// successful values are forwarded without an additional finite-value check.
fn make_float_field(initial: f64, _cell_key: (u64, ColumnId), on_exit: Rc<dyn Fn(EditExitReason, Option<PropertyValue>)>) -> TextField {
    let mut tf = TextField::new()
        .with_text(PropertyValue::Float(initial).display_text())
        .with_input_mode(TextInputMode::Decimal);
    tf.set_select_all_on_capture(true);

    let on_exit_submit = on_exit.clone();
    tf.set_on_submit(move |text: &str| match text.trim().parse::<f64>() {
        Ok(v) => on_exit_submit(EditExitReason::Commit, Some(PropertyValue::Float(v))),
        Err(_) => on_exit_submit(EditExitReason::Cancel, None),
    });
    let on_exit_cancel = on_exit;
    tf.set_on_cancel(move || {
        on_exit_cancel(EditExitReason::Cancel, None);
    });

    tf
}

// Use strict resolution and enumerated raw OptionIds as Choice indices.
// ExistingOption commits a cloned option vector; CustomValue is ignored.
// Construction-time popup state remains separate from mounting and Capture.
fn make_combo_box(selected: usize, options: Vec<String>, _cell_key: (u64, ColumnId), on_exit: Rc<dyn Fn(EditExitReason, Option<PropertyValue>)>) -> ComboBox {
    let resolver = ResolverHandle::new(DefaultSelectionResolver::strict());
    let mut cb = ComboBox::new(resolver);
    let opts: Vec<(OptionId, &str)> = options.iter().enumerate().map(|(i, s)| (OptionId::from_raw(i as u64), s.as_str())).collect();
    cb.set_options(&opts);

    if selected < options.len() {
        cb.set_input_text(options[selected].clone())
            .expect("new ComboBox accepts construction props before mounting");
    }

    let options_for_commit = options;
    let on_exit_commit = on_exit.clone();
    cb.set_on_committed(move |committed: &CommittedValue| {
        // SPEC-HAL-260A FORBID-PE-AUTO-MATCH-AT-COMMIT commits the chosen option ID without matching input text.
        if let CommittedValue::ExistingOption(opt_id) = committed {
            let new_selected = opt_id.raw() as usize;
            let new_value = PropertyValue::Choice {
                selected: new_selected,
                options:  options_for_commit.clone(),
            };
            on_exit_commit(EditExitReason::Commit, Some(new_value));
        }
        // CustomValue produces no exit callback here.
    });
    let on_exit_cancel = on_exit;
    cb.set_on_cancelled(move || {
        on_exit_cancel(EditExitReason::Cancel, None);
    });

    // Request the existing construction-time popup state; host mounting and input authority remain separate.
    cb.open_popup();

    cb
}

// Forward committed Color payloads as Commit and cancellation as Cancel/None.
fn make_color_picker_field(initial: Color, _cell_key: (u64, ColumnId), on_exit: Rc<dyn Fn(EditExitReason, Option<PropertyValue>)>) -> ColorPickerField {
    let mut field = ColorPickerField::new().with_color(initial);

    let on_exit_commit = on_exit.clone();
    field.set_on_committed(move |c: Color| {
        on_exit_commit(EditExitReason::Commit, Some(PropertyValue::Color(c)));
    });
    let on_exit_cancel = on_exit;
    field.set_on_cancelled(move || {
        on_exit_cancel(EditExitReason::Cancel, None);
    });

    field
}

// Both Some shortcut and None/clear changes commit KeyBinding(new_value).
// Only the cancellation callback reports Cancel without a value.
fn make_keybind_editor(initial: Option<Shortcut>, _cell_key: (u64, ColumnId), on_exit: Rc<dyn Fn(EditExitReason, Option<PropertyValue>)>) -> KeybindEditor {
    let on_exit_commit = on_exit.clone();
    let on_exit_cancel = on_exit;

    KeybindEditor::new()
        .with_value(initial)
        .on_change(move |new_value: Option<Shortcut>| {
            on_exit_commit(EditExitReason::Commit, Some(PropertyValue::KeyBinding(new_value)));
        })
        .on_cancel(move || {
            on_exit_cancel(EditExitReason::Cancel, None);
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        time::Instant,
    };

    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            event::{FusedInputEvent, InteractionDomainState, KeyCode, Modifiers, PhysicalKeyCode, WindowId},
            event_router::EventRouter,
            icon::IconRegistry,
            layout::Constraints,
            math::Size,
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::{actions::ActionId, binding_registry::BindingRegistry},
    };

    #[test]
    fn hal201_cell_model_projection_binds_unique_values_without_rewriting_display_or_emitting_commits() {
        use crate::core::composite_text_edit::{CompositeEditOutcome, CompositeEditorOwnerContext};

        for theme in [Theme::dark(), Theme::light()] {
            let calls = Rc::new(Cell::new(0));
            let sink = calls.clone();
            let last = 511;
            let mut options: Vec<_> = (0..last).map(|index| (format!("Display {index}"), format!("value:{index}"))).collect();
            options[0] = ("Manual label".into(), "manual".into());
            options.push(("Cascade label".into(), "chain".into()));
            let mut spec = ComboBoxCellEditorSpec {
                current_value: "chain".into(),
                options,
            };
            let widget = DefaultCellEditorFactory::new().create_combo_box_editor(&spec, (17, ColumnId::new()), Box::new(move |_| sink.set(sink.get() + 1)));
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(crate::widgets::flex::Flex::column()), None, 0);
            let node = tree.add_child(root, widget, None, 0);
            tree.node_mut(node).unwrap().cell_editor_presentation = crate::core::appearance::CellEditorPresentation::CellIntegrated;
            let mut scene = RetainedSceneTestHarness::new();
            let mut engine = FontManagerTextEngine::new();
            scene.frame(&mut tree, root, Constraints::tight(Size::new(230.0, 400.0)), &theme, &mut engine, &IconRegistry::new(&[]));
            let host = tree.node(node).unwrap().id();
            let editor = tree.composite_editor_id(host).unwrap();
            let selected = |tree: &WidgetTree| {
                let combo = tree.node(node).unwrap().widget().as_any().downcast_ref::<ComboBox>().unwrap();
                (combo.selected_option(), combo.input_text().to_owned())
            };
            assert_eq!(selected(&tree), (Some(OptionId::from_raw(last as u64)), "chain".into()));
            let mut router = EventRouter::new();
            let mut domain = InteractionDomainState::new();
            let mut sync = |tree: &mut WidgetTree, spec: ComboBoxCellEditorSpec| {
                CompositeEditorOwnerContext {
                    tree,
                    router: &mut router,
                    domain: &mut domain,
                    text_engine: &mut engine,
                    frame_time_ms: 0,
                }
                .sync_combo_box(&editor, spec)
            };
            assert_eq!(sync(&mut tree, spec.clone()).outcome, CompositeEditOutcome::Unchanged);

            spec.options.swap(0, last);
            assert_eq!(sync(&mut tree, spec.clone()).outcome, CompositeEditOutcome::Applied);
            assert_eq!(selected(&tree), (Some(OptionId::from_raw(0)), "chain".into()));
            spec.options[1].1 = "chain".into();
            assert!(sync(&mut tree, spec.clone()).applied());
            assert_eq!(selected(&tree), (None, "chain".into()), "ambiguous committed values establish no identity");
            spec.current_value = "Manual label".into();
            assert!(sync(&mut tree, spec.clone()).applied());
            assert_eq!(selected(&tree), (None, "Manual label".into()), "a displayed label is not a committed value");
            spec.options[last].1.clear();
            assert!(sync(&mut tree, spec.clone()).applied());
            assert_eq!(selected(&tree), (Some(OptionId::from_raw(last as u64)), "Manual label".into()), "the existing empty-value fallback is authoritative");
            assert_eq!(sync(&mut tree, spec).outcome, CompositeEditOutcome::Unchanged);
            assert_eq!(calls.get(), 0);
            assert!(domain.focus_manager.focused().is_none());
        }
    }

    #[test]
    fn composite_editor_factory_commit_uses_current_mapping_and_one_callback_slot() {
        let values = Rc::new(RefCell::new(Vec::new()));
        let observed = Rc::clone(&values);
        let factory = DefaultCellEditorFactory::new();
        let widget = factory.create_combo_box_editor(
            &ComboBoxCellEditorSpec {
                current_value: "Same".into(),
                options:       vec![("Same".into(), "old".into())],
            },
            (1, ColumnId::new()),
            Box::new(move |value| observed.borrow_mut().push(value)),
        );
        let mut tree = WidgetTree::new();
        let root = tree.create_root(widget, None, 0);
        let owner = tree.node(root).unwrap().id();
        tree.node_mut(root)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ComboBox>()
            .unwrap()
            .set_options_with_values(&[(OptionId::from_raw(0), "Same", "new")]);

        let mut engine = FontManagerTextEngine::new();
        let mut scene = RetainedSceneTestHarness::new();
        scene.frame(&mut tree, root, Constraints::tight(Size::new(240.0, 40.0)), &Theme::dark(), &mut engine, &IconRegistry::new(&[]));
        let mut router = EventRouter::new();
        let mut domain = InteractionDomainState::new();
        let mut bindings = BindingRegistry::new();
        router.request_focus_with_text_engine(&mut tree, owner, &mut domain, Some(&mut engine));

        // Removing the highlighted option must preserve the resolver's refusal:
        // no stale initial mapping, child reset, callback, or Capture release.
        assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), &mut domain, &mut engine, None,));
        router.route_input_event(
            &mut tree,
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         Instant::now(),
                key_code:     KeyCode::Down,
                physical_key: PhysicalKeyCode::ArrowDown,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
            Some(root),
            &mut engine,
            None,
            &mut domain,
            &mut bindings,
        );
        let editor = tree.composite_editor_id(owner).unwrap();
        let before_rejection = tree.composite_editor_snapshot(&editor).unwrap();
        tree.node_mut(root)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ComboBox>()
            .unwrap()
            .set_options_with_values(&[]);
        router.route_input_event(
            &mut tree,
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         Instant::now(),
                key_code:     KeyCode::Enter,
                physical_key: PhysicalKeyCode::Enter,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
            Some(root),
            &mut engine,
            None,
            &mut domain,
            &mut bindings,
        );
        assert_eq!(tree.composite_editor_snapshot(&editor).unwrap(), before_rejection);
        assert!(values.borrow().is_empty());
        assert_eq!(domain.keyboard_mode, crate::core::event::KeyboardAuthorityMode::Capture);
        assert_eq!(domain.focus_manager.focused(), Some(owner));
        let combo = tree.node_mut(root).unwrap().widget_mut().as_any_mut().downcast_mut::<ComboBox>().unwrap();
        assert!(combo.take_committed().is_none());
        combo.set_options_with_values(&[(OptionId::from_raw(0), "Same", "new")]);

        let public_calls = Rc::new(Cell::new(0));
        for commit in 0..2 {
            if commit == 1 {
                let calls = Rc::clone(&public_calls);
                tree.node_mut(root)
                    .unwrap()
                    .widget_mut()
                    .as_any_mut()
                    .downcast_mut::<ComboBox>()
                    .unwrap()
                    .set_on_committed(move |_| calls.set(calls.get() + 1));
            }
            if domain.keyboard_mode != crate::core::event::KeyboardAuthorityMode::Capture {
                assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), &mut domain, &mut engine, None,));
            }
            for (key_code, physical_key) in [(KeyCode::Down, PhysicalKeyCode::ArrowDown), (KeyCode::Enter, PhysicalKeyCode::Enter)] {
                router.route_input_event(
                    &mut tree,
                    FusedInputEvent::KeyDown {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        key_code,
                        physical_key,
                        reservation: None,
                        modifiers: Modifiers::default(),
                        repeat: false,
                    },
                    Some(root),
                    &mut engine,
                    None,
                    &mut domain,
                    &mut bindings,
                );
            }
        }
        assert_eq!(&*values.borrow(), &["new".to_owned()]);
        assert_eq!(public_calls.get(), 1);
    }
}
