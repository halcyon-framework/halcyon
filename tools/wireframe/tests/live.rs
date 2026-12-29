use std::time::Instant;

use halcyon::{
    core::{
        app::{EngineTicker, layout_tree},
        composition::{child_handles, mount as mount_recipe, scroll_area, widget},
        layout::{Constraints, FlexParams},
        math::Size,
        rect_authority::LayoutAuthorityGuard,
        theme::Theme,
        widget::Widget,
        widget_tree::{ControlSubtreePlacement, WidgetAccessError},
    },
    model::time_value::TimeValue,
    platform::font_manager_text_engine::FontManagerTextEngine,
    prelude::{Flex, Label, TextField, WidgetHandle, WidgetTree},
    widgets::{combo_box::ComboBox, scroll_area::ScrollArea, text_area::TextArea, time_picker::TimePicker},
};
use halcyon_wireframe::{
    Command, Design, Key, LiveDocument, Node, Outcome, PlacementPatch, Slot, WidgetKind, WidgetSpec,
    catalog::{Direction, Field, FlexOptions, GroupBoxChanges, TabChanges, TabPanel, TextAreaOptions, TextFieldChanges, WidgetPatch},
};
use serde_json::{Value, json};

fn mount(design: Design) -> (WidgetTree, WidgetHandle<Flex>, LiveDocument) {
    let mut tree = WidgetTree::new();
    let host = tree.create_root(Box::new(Flex::column()), None, 0);
    let host = tree.widget_handle::<Flex>(host).unwrap();
    let preview = LiveDocument::mount(&mut tree, &host, design).unwrap();

    (tree, host, preview)
}

fn settings() -> Design {
    Design::from_json(include_bytes!("../designs/settings.json")).unwrap()
}

fn dashboard() -> Design {
    Design::from_json(include_bytes!("../designs/dashboard.json")).unwrap()
}

fn configure(key: &str, properties: WidgetPatch) -> Command {
    Command::ConfigureWidget {
        key:        Key::from(key),
        properties: Some(properties),
        flex:       PlacementPatch::default(),
    }
}

#[test]
fn live_move_inverse_and_shell_change_preserve_the_editor_document_and_selection() {
    let (mut tree, host, mut live) = mount(settings());
    let key = Key::from("account-field");
    let field = tree.typed_widget_handle::<TextField>(live.control(&key).unwrap()).unwrap();
    let branch = live.handle(&Key::from("name-editor")).unwrap().clone();
    let root = live.handle(&Key::from("root")).unwrap().clone();
    let label = tree.typed_widget_handle::<Label>(live.handle(&Key::from("name-label")).unwrap()).unwrap();
    assert!(tree.read_widget(&label, Widget::hit_testable).unwrap());

    assert!(tree.set_text_field_text(&field, "Entered in preview").unwrap());
    tree.update_widget(&field, |field, effects| {
        field.select_all();
        effects.invalidate_paint();
    })
    .unwrap();
    let observed = tree.read_widget(&field, TextField::capture_edit_handoff).unwrap().unwrap();
    assert_ne!(observed.selection_anchor_byte(), observed.selection_head_byte());

    let title = configure(
        "delivery",
        WidgetPatch::GroupBox(GroupBoxChanges {
            title: Field::Set("Notifications".into()),
        }),
    );
    live.execute(&mut tree, title).unwrap();
    let destination = Slot::content("delivery");
    let source = Slot::content("profile");
    live.execute(
        &mut tree,
        Command::MoveWidget {
            key: Key::from("name-editor"),
            to:  destination.clone().at(1),
        },
    )
    .unwrap();
    let recorded = live.design().location(&Key::from("name-editor")).unwrap();
    assert_eq!(recorded, destination.clone().at(1));
    let mounted_parent = tree.resolve_widget(live.slot(&destination).unwrap()).unwrap();
    assert_eq!(tree.parent(tree.resolve_widget(&branch).unwrap()), Some(mounted_parent));

    live.execute(&mut tree, Command::Undo).unwrap();
    let mounted_parent = tree.resolve_widget(live.slot(&source).unwrap()).unwrap();
    assert_eq!(tree.parent(tree.resolve_widget(&branch).unwrap()), Some(mounted_parent));
    live.execute(&mut tree, Command::Redo).unwrap();

    let placeholder = configure(
        "account-field",
        WidgetPatch::TextField(TextFieldChanges {
            placeholder: Field::Set("Changed placeholder".into()),
            ..TextFieldChanges::default()
        }),
    );
    live.execute(&mut tree, placeholder).unwrap();
    let current = tree.read_widget(&field, TextField::capture_edit_handoff).unwrap().unwrap();
    assert_eq!(current.text(), observed.text());
    assert_eq!(current.selection_head_byte(), observed.selection_head_byte());
    assert_eq!(current.selection_anchor_byte(), observed.selection_anchor_byte());
    assert_eq!(tree.read_widget(&field, |field| field.placeholder().map(str::to_owned)).unwrap(), Some("Changed placeholder".into()));

    let snapshot = match live.execute(&mut tree, Command::Snapshot).unwrap() {
        Outcome::Snapshot { design } => design,
        _ => unreachable!(),
    };
    assert!(!serde_json::to_string(&snapshot).unwrap().contains("Entered in preview"));
    let branch_key = Key::from("name-editor");
    live.execute(&mut tree, Command::RemoveWidget { key: branch_key.clone() }).unwrap();
    assert_eq!(tree.resolve_widget(&field), Err(WidgetAccessError::RetiredMount));
    live.execute(&mut tree, Command::Undo).unwrap();
    let restored = tree.typed_widget_handle::<TextField>(live.control(&key).unwrap()).unwrap();
    assert_eq!(tree.read_widget(&restored, |field| field.text().to_owned()).unwrap(), "Alex Chen");
    assert_ne!(&restored, &field);
    assert_eq!(tree.resolve_widget(&field), Err(WidgetAccessError::RetiredMount));
    assert_eq!(child_handles(&tree, &host).unwrap(), [root]);
}

#[test]
fn checked_controls_retain_mounts_and_preview_values_after_transfer_into_a_row() {
    let note = Key::from("note");
    let time = Key::from("time");
    let combo = Key::from("choice");
    let scroller = Key::from("scroller");
    let row = Slot::content("row");
    let summary = Key::from("summary");
    let mut design = Design::blank();
    design.root.slots.insert(
        "content".into(),
        vec![
            Node::new(
                note.clone(),
                WidgetSpec::TextArea(TextAreaOptions {
                    initial: "Authored note".into(),
                }),
            ),
            Node::new(time.clone(), WidgetKind::TimePicker.defaults()),
            Node::new(combo.clone(), WidgetKind::ComboBox.defaults()),
            Node::new(scroller.clone(), WidgetKind::ScrollArea.defaults()).with_slot("content", vec![Node::new(summary.clone(), WidgetKind::Label.defaults())]),
            Node::new(
                row.parent.clone(),
                WidgetSpec::Flex(FlexOptions {
                    direction: Direction::Row,
                    ..FlexOptions::default()
                }),
            ),
        ],
    );

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let host = mount_recipe(&mut tree, root, scroll_area(widget(Flex::column()).capture()).with_flex(FlexParams::flexible(1.0))).unwrap();
    let mut live = LiveDocument::mount(&mut tree, &host, design).unwrap();
    let note_branch = live.handle(&note).unwrap().clone();
    let time_branch = live.handle(&time).unwrap().clone();
    let note_control = live.control(&note).unwrap().clone();
    let time_control = live.control(&time).unwrap().clone();
    let note_handle = tree.typed_widget_handle::<TextArea>(&note_control).unwrap();
    let time_handle = tree.typed_widget_handle::<TimePicker>(&time_control).unwrap();
    let combo_handle = tree.typed_widget_handle::<ComboBox>(live.control(&combo).unwrap()).unwrap();
    let scroller_handle = tree.typed_widget_handle::<ScrollArea>(live.control(&scroller).unwrap()).unwrap();
    let content = live.slot(&Slot::content(scroller.clone())).unwrap();
    assert_eq!(tree.read_widget(&scroller_handle, ScrollArea::content).unwrap(), tree.resolve_widget(content).unwrap());
    assert_ne!(live.handle(&combo), Some(&combo_handle.erase()));
    assert_ne!(live.handle(&scroller), Some(&scroller_handle.erase()));
    assert_ne!(note_branch, note_control);
    assert_ne!(time_branch, time_control);
    assert_eq!(live.control(&summary), live.handle(&summary));
    assert!(live.control(&Key::from("unknown")).is_none());

    tree.update_widget(&note_handle, |editor, effects| {
        editor.replace_text("Edited in preview", effects);
    })
    .unwrap();
    let committed_time = TimeValue::new(9, 45, None);
    tree.update_widget(&time_handle, |picker, effects| {
        picker.set_value(committed_time);
        effects.invalidate_paint();
    })
    .unwrap();

    for key in [&time, &note] {
        live.execute(
            &mut tree,
            Command::MoveWidget {
                key: key.clone(),
                to:  row.clone().append(),
            },
        )
        .unwrap();
    }
    live.execute(&mut tree, Command::Undo).unwrap();
    assert_eq!(live.control(&note), Some(&note_control));
    live.execute(&mut tree, Command::Redo).unwrap();
    assert_eq!(child_handles(&tree, live.slot(&row).unwrap()).unwrap(), [time_branch, note_branch]);
    assert_eq!(live.control(&note), Some(&note_control));
    assert_eq!(live.control(&time), Some(&time_control));
    assert_eq!(tree.read_widget(&note_handle, |editor| editor.text().to_owned()).unwrap(), "Edited in preview");
    assert_eq!(tree.read_widget(&time_handle, TimePicker::value).unwrap(), committed_time);
    assert_eq!(
        live.design().node(&note).unwrap().widget,
        WidgetSpec::TextArea(TextAreaOptions {
            initial: "Authored note".into(),
        })
    );

    let mut ticker = EngineTicker::new(Instant::now());
    let mut text = FontManagerTextEngine::new_with_system_ui();
    ticker.begin_frame();
    let _phase = LayoutAuthorityGuard::enter();
    layout_tree(&mut tree, root, Constraints::tight(Size::new(640.0, 480.0)), &Theme::default(), &mut text, None);
    for control in [&note_control, &time_control] {
        let id = tree.resolve_widget(control).unwrap();
        let rect = tree.get_rect(id).unwrap();
        let content = tree.get_content_size(id).unwrap();
        assert!(rect.width.is_finite() && rect.height.is_finite() && rect.width > 0.0 && rect.height > 0.0);
        assert!(content.width.is_finite() && content.height.is_finite());
    }
}

#[test]
fn refused_tab_shell_change_reverses_prior_transfers_and_retires_only_the_candidate() {
    let (mut tree, _, mut live) = mount(settings());
    let original = live.design().clone();
    let tab = live.handle(&Key::from("settings-tabs")).unwrap().clone();
    let account = live.slot(&Slot::new("settings-tabs", "account")).unwrap().clone();
    let appearance = live.slot(&Slot::new("settings-tabs", "appearance")).unwrap().clone();
    let original_account = child_handles(&tree, &account).unwrap();
    let original_appearance = child_handles(&tree, &appearance).unwrap();
    let refused = tree.resolve_widget(&appearance).unwrap();
    let children = tree.children(refused);
    tree.set_control_subtree_order(refused, &children, ControlSubtreePlacement::Main { z_index: 16 })
        .unwrap();
    let count = tree.node_count();

    let patch = configure(
        "settings-tabs",
        WidgetPatch::TabLayout(TabChanges {
            panels: Field::Set(vec![
                TabPanel {
                    key:   "account".into(),
                    label: "General".into(),
                },
                TabPanel {
                    key:   "appearance".into(),
                    label: "Style".into(),
                },
            ]),
            ..TabChanges::default()
        }),
    );
    assert!(live.execute(&mut tree, patch).unwrap_err().to_string().contains("structural role"));
    assert_eq!(tree.node_count(), count);
    assert_eq!(child_handles(&tree, &account).unwrap(), original_account);
    assert_eq!(child_handles(&tree, &appearance).unwrap(), original_appearance);
    assert_eq!(live.handle(&Key::from("settings-tabs")), Some(&tab));
    assert_eq!(*live.design(), original);
    assert_eq!(live.history().undo, 0);
}

#[test]
fn dashboard_split_slots_clear_independently_and_compose_replaces_only_the_design() {
    let (mut tree, host, mut live) = mount(dashboard());
    let first = Slot::new("review-split", "first");
    let second = Slot::new("review-split", "second");
    let retained = child_handles(&tree, live.slot(&first).unwrap()).unwrap();
    let date = live.handle(&Key::from("review-date")).unwrap().clone();
    live.execute(&mut tree, Command::ClearChildren { from: second.clone() }).unwrap();
    assert_eq!(child_handles(&tree, live.slot(&first).unwrap()).unwrap(), retained);
    assert!(child_handles(&tree, live.slot(&second).unwrap()).unwrap().is_empty());
    assert_eq!(tree.resolve_widget(&date), Err(WidgetAccessError::RetiredMount));

    live.execute(&mut tree, Command::Undo).unwrap();
    assert_ne!(live.handle(&Key::from("review-date")), Some(&date));
    let root = live.handle(&Key::from("root")).unwrap().clone();
    live.execute(&mut tree, Command::Compose { design: settings() }).unwrap();
    assert_eq!(tree.resolve_widget(&root), Err(WidgetAccessError::RetiredMount));
    assert_eq!(child_handles(&tree, &host).unwrap().len(), 1);
    assert_eq!(*live.design(), settings());
    live.execute(&mut tree, Command::Undo).unwrap();
    assert_eq!(*live.design(), dashboard());
}

#[test]
fn every_catalog_default_and_property_schema_mounts_and_qualifies() {
    let (mut tree, host, mut live) = mount(Design::blank());
    let slot = Slot::content("root");
    let variants = halcyon_wireframe::catalog();
    assert_eq!(variants.len(), WidgetKind::ALL.len());
    for entry in &variants {
        let key = entry.kind.name();
        let node = Node::new(key, entry.default.clone());
        live.execute(
            &mut tree,
            Command::AddWidget {
                at: slot.clone().append(),
                node,
            },
        )
        .unwrap();

        let value = serde_json::to_value(&entry.default).unwrap();
        let outcome = live.execute(&mut tree, configure(key, serde_json::from_value(value.clone()).unwrap())).unwrap();
        assert!(matches!(outcome, Outcome::Edited { change } if !change.changed));
        assert!(tree.resolve_widget(live.handle(&Key::from(key)).unwrap()).is_ok());

        if let Some(properties) = edited_properties(entry.kind) {
            let patch = serde_json::from_value(json!({ "kind": key, "properties": properties })).unwrap();
            let outcome = live.execute(&mut tree, configure(key, patch)).unwrap();
            assert!(matches!(outcome, Outcome::Edited { change } if change.changed), "{key}");
        }
    }

    let mut ticker = EngineTicker::new(Instant::now());
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let root = tree.resolve_widget(&host).unwrap();
    ticker.begin_frame();
    let _phase = LayoutAuthorityGuard::enter();
    layout_tree(&mut tree, root, Constraints::tight(Size::new(600.0, 900.0)), &Theme::default(), &mut text, None);
}

fn edited_properties(kind: WidgetKind) -> Option<Value> {
    use WidgetKind as K;
    Some(match kind {
        K::Flex => json!({"spacing": 11.0}),
        K::Container => json!({"width": 320.0, "height": 60.0}),
        K::GroupBox => json!({"title": "Options"}),
        K::Card => json!({"title":"Frame", "radius": 4.0}),
        K::TabLayout => json!({"selected": "details"}),
        K::SplitLayout => json!({"direction":"column", "ratio": 0.6}),
        K::FormSection => json!({"title":"Profile","description":"Optional values"}),
        K::WindowRegion => json!({"title":"Summary","height":180.0}),
        K::Button => json!({"text":"Continue"}),
        K::ComboBox => json!({"label":"Source","value":"second","allow_empty":true,"empty_label":"Unassigned"}),
        K::TextField => json!({"initial":"Authored name","placeholder":"Name"}),
        K::TextArea => json!({"initial":"First\nSecond"}),
        K::Checkbox => json!({"label":"Enable reports","checked":true}),
        K::Switch => json!({"label":"Active","on":true}),
        K::Slider => json!({"style":"pill","show_value":true,"value_side":"left","value":70}),
        K::SpinBox => json!({"min":10,"max":1000,"step":5,"value":15,"label":"Items"}),
        K::RadioGroup => json!({"selected":"second"}),
        K::TimePicker => json!({"hour":12,"minute":15,"second":30,"show_seconds":true}),
        K::ColorPickerField => json!({"color":[12,34,56]}),
        K::SegmentedControl => json!({"selected":1}),
        K::RangeSlider => json!({"min":0,"max":55,"low":18,"high":50,"label":"Limits"}),
        K::Label => json!({"text":"Heading","size":15.0,"color":[12,34,56]}),
        K::SectionHeader => json!({"text":"Delivery","secondary":"Choose a channel"}),
        K::AuxiliaryText => json!({"text":"Required"}),
        K::TextBlock => json!({"text":"Two words","font_size":16.0,"align":"center"}),
        K::Divider => json!({"orientation":"column"}),
        K::FixedSpacer => json!({"height":24}),
        K::ProgressBar => json!({"value":0.8}),
        K::BusyIndicator => json!({"label":"Loading results"}),
        K::Gauge => json!({"min":-20,"max":80,"value":22,"label":"Degrees"}),
        K::LinearGauge => json!({"min":10,"max":20,"value":16,"label":"Queue"}),
        K::Sparkline => json!({"data":[5.0,6.0,4.0]}),
        K::ScrollArea | K::FlexSpacer | K::DatePickerField => return None,
    })
}
