use halcyon_wireframe::{
    Command, Design, Document, Key, LIMITS, Node, Outcome, PlacementPatch, Slot, WidgetKind, WidgetSpec,
    catalog::{Field, LabelChanges, WidgetPatch},
};
use serde_json::json;

fn settings() -> Design {
    Design::from_json(include_bytes!("../designs/settings.json")).unwrap()
}

fn changed(outcome: Outcome) -> bool {
    match outcome {
        Outcome::Edited { change } => change.changed,
        _ => panic!("expected an edit receipt"),
    }
}

#[test]
fn supplied_designs_and_snapshots_round_trip() {
    for input in [
        include_bytes!("../designs/blank.json").as_slice(),
        include_bytes!("../designs/settings.json").as_slice(),
        include_bytes!("../designs/dashboard.json").as_slice(),
    ] {
        let design = Design::from_json(input).unwrap();
        let mut document = Document::new(design.clone()).unwrap();
        let Outcome::Snapshot { design: snapshot } = document.execute(Command::Snapshot).unwrap() else {
            panic!("snapshot")
        };
        assert_eq!(Design::from_json(&serde_json::to_vec(&snapshot).unwrap()).unwrap(), design);
        let Outcome::Hierarchy { entries } = document.execute(Command::Hierarchy).unwrap() else {
            panic!("hierarchy")
        };
        assert_eq!(entries.first().unwrap().key.as_str(), "root");
        assert!(entries[0].location.is_none());
        assert_eq!(entries.len(), design.hierarchy().len());
    }
}

#[test]
fn refusal_keeps_authored_state_and_history() {
    let source = settings();
    let mut document = Document::new(source.clone()).unwrap();

    let select = |key| Key::from(key);
    let bad = [
        Command::RemoveWidget { key: select("root") },
        Command::RemoveWidget { key: select("account-field") },
        Command::ClearChildren {
            from: Slot::content("account-field"),
        },
        Command::AddWidget {
            at:   Slot::content("root").at(99),
            node: Node::new("new", WidgetKind::Button.defaults()),
        },
        Command::AddWidget {
            at:   Slot::content("root").append(),
            node: Node::new("profile", WidgetKind::Button.defaults()),
        },
        Command::MoveWidget {
            key: select("name-editor"),
            to:  Slot::content("account-field").append(),
        },
        Command::MoveWidget {
            key: select("name-editor"),
            to:  Slot::new("settings-tabs", "absent").append(),
        },
        Command::ConfigureWidget {
            key:        select("account-field"),
            properties: Some(WidgetPatch::Label(LabelChanges::default())),
            flex:       PlacementPatch::default(),
        },
        Command::ConfigureWidget {
            key:        select("account-field"),
            properties: None,
            flex:       PlacementPatch {
                grow: Field::Set(f32::INFINITY),
                ..PlacementPatch::default()
            },
        },
    ];

    for command in bad {
        assert!(document.execute(command).is_err());
        assert_eq!(*document.design(), source);
        assert_eq!(document.history().undo, 0);
        assert_eq!(document.history().redo, 0);
    }
    assert!(matches!(document.design().node(&select("name-label")).unwrap().widget, WidgetSpec::Label(_)));
}

#[test]
fn typed_partial_changes_clear_nullable_fields_and_leave_omitted_values() {
    let mut document = Document::new(settings()).unwrap();
    let command = serde_json::from_value(json!({
        "op":"configure_widget", "key":"name-label",
        "properties":{"kind":"Label","properties":{"target":null}},
        "flex":{"grow":1.0}
    }))
    .unwrap();
    assert!(changed(document.execute(command).unwrap()));
    let updated = document.design().node(&Key::from("name-label")).unwrap();
    let WidgetSpec::Label(options) = &updated.widget else { panic!("label") };
    assert_eq!(options.text, "Display name");
    assert_eq!(options.target, None);
    assert_eq!(updated.placement().grow, 1.0);
    assert_eq!(updated.placement().shrink, 1.0);
    assert!(changed(document.execute(Command::Undo).unwrap()));
    assert_eq!(*document.design(), settings());
    assert!(changed(document.execute(Command::Redo).unwrap()));
    assert!(changed(
        document
            .execute(Command::RemoveWidget {
                key: Key::from("account-field"),
            })
            .unwrap()
    ));
}

#[test]
fn ordered_moves_and_equal_edits_use_bounded_history() {
    let mut document = Document::new(settings()).unwrap();
    let key = Key::from("name-editor");
    let to = Slot::content("delivery").at(1);
    let moved = Command::MoveWidget {
        key: key.clone(),
        to:  to.clone(),
    };
    assert!(changed(document.execute(moved.clone()).unwrap()));
    assert_eq!(document.design().location(&key), Some(to));
    assert!(!changed(document.execute(moved).unwrap()));
    assert_eq!(document.history().undo, 1);
    assert!(changed(document.execute(Command::Undo).unwrap()));
    assert_eq!(document.history().redo, 1);
    assert!(!changed(document.execute(Command::Annotate { key: key.clone(), note: None }).unwrap()));
    assert_eq!(document.history().redo, 1);

    for index in 0..LIMITS.history + 3 {
        assert!(changed(
            document
                .execute(Command::Annotate {
                    key:  key.clone(),
                    note: Some(index.to_string()),
                })
                .unwrap()
        ));
    }
    assert_eq!(document.history().undo, LIMITS.history);
    assert_eq!(document.history().redo, 0);
    for _ in 0..LIMITS.history {
        assert!(changed(document.execute(Command::Undo).unwrap()));
    }
    assert!(!changed(document.execute(Command::Undo).unwrap()));
    assert_eq!(document.history().redo, LIMITS.history);
}

#[test]
fn validation_refuses_unknown_data_and_each_document_bound() {
    let command = |properties| json!({"op":"configure_widget","key":"any","properties":{"kind":"Label","properties":properties}});
    assert!(serde_json::from_value::<Command>(command(json!({"unknown":1}))).is_err());
    assert!(serde_json::from_value::<Command>(command(json!({"size":"large"}))).is_err());
    assert!(serde_json::from_value::<Command>(json!({"op":"save","path":"x"})).is_err());

    let invalid = [
        br#"{"version":2,"root":{"key":"root","widget":{"kind":"Flex","properties":{}}}}"#.as_slice(),
        br#"{"version":1,"root":{"key":"root","widget":{"kind":"Mystery","properties":{}}}}"#.as_slice(),
        br#"{"version":1,"root":{"key":"root","widget":{"kind":"Flex","properties":{}},"slots":{"content":[],"content":[]}}}"#.as_slice(),
        br#"{"version":1,"root":{"key":"root","widget":{"kind":"Flex","properties":{}},"slots":{"private":[]}}}"#.as_slice(),
    ];
    for bytes in invalid {
        assert!(Design::from_json(bytes).is_err());
    }

    assert!(Design::from_json(&vec![b' '; LIMITS.design_bytes + 1]).is_err());
    let mut design = Design::blank();
    design.root.note = Some("x".repeat(LIMITS.text_bytes + 1));
    assert_eq!(design.validate().unwrap_err().field, "note");
    design.root.note = None;
    let mut node = Node::new("end", WidgetKind::Label.defaults());
    for depth in 0..=LIMITS.depth {
        node = Node::new(format!("level-{depth}"), WidgetKind::Flex.defaults()).with_slot("content", vec![node]);
    }
    design.root.slots.insert("content".into(), vec![node]);
    assert!(design.validate().unwrap_err().reason.contains("nesting"));
    design
        .root
        .slots
        .insert("content".into(), (0..LIMITS.nodes).map(|id| Node::new(id.to_string(), WidgetKind::Button.defaults())).collect());
    assert!(design.validate().unwrap_err().reason.contains("node"));
}
