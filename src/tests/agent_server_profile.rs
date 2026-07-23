use crate::core::agent::{
    AgentAction, AgentModifiers, AgentQuery, KeyCode, MAX_AGENT_FIND_LIMIT,
    MAX_AGENT_WIDGET_CHILDREN,
};
use crate::core::agent_server::{AgentForwardError, AgentServerProfile, try_forward_agent_action};
use crate::core::app::{convert_agent_action, process_agent_query};
use crate::core::event::{FusedInputEvent, InteractionDomainState};
use crate::core::event_router::EventRouter;
use crate::core::math::RectF;
use crate::core::rect_authority::LayoutAuthorityGuard;
use crate::core::widget_tree::WidgetTree;
use crate::widgets::label::Label;

fn development_profile() -> AgentServerProfile {
    AgentServerProfile::DevelopmentUiControl
}

#[test]
fn development_profile_admits_only_bounded_queries_and_ordinary_input() {
    let mut actions = vec![
        AgentAction::Click { widget_id: 1 },
        AgentAction::DoubleClick { widget_id: 1 },
        AgentAction::Focus { widget_id: 1 },
        AgentAction::Scroll {
            widget_id: 1,
            delta_y: 120.0,
        },
        AgentAction::KeyPress {
            key: KeyCode::Enter,
            modifiers: AgentModifiers::default(),
        },
        AgentAction::TypeText {
            text: "inspection input".to_string(),
        },
        AgentAction::Query(AgentQuery::FocusState),
        AgentAction::Query(AgentQuery::WidgetState { widget_id: 1 }),
        AgentAction::Query(AgentQuery::FindWidgets {
            widget_type: Some("Label".to_string()),
            label_contains: None,
            limit: None,
        }),
    ];

    for action in &mut actions {
        development_profile().authorize_action(action).unwrap();
    }

    let AgentAction::Query(AgentQuery::FindWidgets { limit, .. }) = actions.last().unwrap() else {
        panic!("expected find_widgets query");
    };
    assert_eq!(*limit, Some(32));
}

#[test]
fn development_profile_rejects_composition_window_and_unbounded_actions() {
    let denied = vec![
        AgentAction::Sequence(vec![AgentAction::Click { widget_id: 1 }]),
        AgentAction::AddWidget {
            parent_id: 1,
            widget_type: "Label".to_string(),
            index: None,
            config: serde_json::json!({}),
            hint: None,
        },
        AgentAction::RemoveWidget { widget_id: 1 },
        AgentAction::ClearChildren { widget_id: 1 },
        AgentAction::MoveWidget {
            widget_id: 1,
            new_parent_id: 2,
            index: None,
        },
        AgentAction::ConfigureWidget {
            widget_id: 1,
            config: serde_json::json!({}),
        },
        AgentAction::SetHint {
            widget_id: 1,
            hint: "hint".to_string(),
        },
        AgentAction::Snapshot {
            name: "snapshot".to_string(),
            format: None,
        },
        AgentAction::CreateTabLayout {
            parent_id: 1,
            tabs: vec!["One".to_string()],
            index: None,
        },
        AgentAction::CreateSplitLayout {
            parent_id: 1,
            orientation: "horizontal".to_string(),
            ratio: None,
            index: None,
        },
        AgentAction::CreateFormSection {
            parent_id: 1,
            title: "Title".to_string(),
            description: None,
            index: None,
        },
        AgentAction::CreateWindowRegion {
            parent_id: 1,
            title: "Window".to_string(),
            width: None,
            height: None,
            index: None,
        },
        AgentAction::Annotate {
            widget_id: 1,
            note: "note".to_string(),
        },
        AgentAction::SetWindowSize {
            width: 800.0,
            height: 600.0,
        },
        AgentAction::GetWindowSize {},
        AgentAction::SetResizable { resizable: false },
        AgentAction::MeasureText {
            text: "text".to_string(),
            size: None,
        },
        AgentAction::Query(AgentQuery::VisibleWidgets),
        AgentAction::Query(AgentQuery::TabOrder),
        AgentAction::Query(AgentQuery::WidgetTree),
    ];

    for mut action in denied {
        assert!(development_profile().authorize_action(&mut action).is_err());
    }
}

#[test]
fn rejected_action_never_reaches_engine_channel() {
    let (action_tx, action_rx) = crate::core::agent::agent_action_channel();
    let rejected = try_forward_agent_action(
        development_profile(),
        AgentAction::RemoveWidget { widget_id: 7 },
        &action_tx,
    );
    assert!(matches!(rejected, Err(AgentForwardError::Rejected(_))));
    assert!(action_rx.try_recv().is_err());

    try_forward_agent_action(
        development_profile(),
        AgentAction::Click { widget_id: 7 },
        &action_tx,
    )
    .unwrap();
    assert!(matches!(
        action_rx.try_recv(),
        Ok(AgentAction::Click { widget_id: 7 })
    ));
}

#[test]
fn admitted_click_uses_a_complete_fused_pointer_gesture() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Label::new("target")), None, 0);
    {
        let _layout_authority = LayoutAuthorityGuard::enter();
        tree.set_absolute_paint_rect(root, RectF::new(10.0, 20.0, 100.0, 40.0));
    }
    let widget_id = tree.widget_id_for_node(root).unwrap().0;

    let events = convert_agent_action(
        &AgentAction::Click { widget_id },
        &tree,
        &EventRouter::new(),
    );

    assert_eq!(events.len(), 2);
    assert!(matches!(
        events.as_slice(),
        [
            FusedInputEvent::PointerDown { .. },
            FusedInputEvent::PointerUp { .. }
        ]
    ));
}

#[test]
fn admitted_key_press_uses_a_complete_fused_key_gesture() {
    let events = convert_agent_action(
        &AgentAction::KeyPress {
            key: KeyCode::Enter,
            modifiers: AgentModifiers::default(),
        },
        &WidgetTree::new(),
        &EventRouter::new(),
    );

    assert_eq!(events.len(), 2);
    assert!(matches!(
        events.as_slice(),
        [
            FusedInputEvent::KeyDown { .. },
            FusedInputEvent::KeyUp { .. }
        ]
    ));
}

#[test]
fn targeted_queries_bound_results_and_widget_state_children() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Label::new("root")), None, 0);
    for index in 0..100 {
        tree.add_child(
            root,
            Box::new(Label::new(format!("market row {index}"))),
            None,
            0,
        );
    }
    let domain_state = InteractionDomainState::new();

    let mut find = AgentAction::Query(AgentQuery::FindWidgets {
        widget_type: None,
        label_contains: Some("market row".to_string()),
        limit: Some(usize::MAX),
    });
    development_profile().authorize_action(&mut find).unwrap();
    let AgentAction::Query(query) = find else {
        panic!("expected query");
    };
    let matches = process_agent_query(&query, &tree, &domain_state);
    assert_eq!(matches.as_array().unwrap().len(), MAX_AGENT_FIND_LIMIT);

    let root_id = tree.widget_id_for_node(root).unwrap().0;
    let state = process_agent_query(
        &AgentQuery::WidgetState { widget_id: root_id },
        &tree,
        &domain_state,
    );
    assert_eq!(
        state["children"].as_array().unwrap().len(),
        MAX_AGENT_WIDGET_CHILDREN
    );
    assert_eq!(state["child_count"], 100);
    assert_eq!(state["children_truncated"], true);
}

#[test]
fn full_profile_preserves_wireframe_composition_authority() {
    let mut action = AgentAction::RemoveWidget { widget_id: 1 };
    AgentServerProfile::Full
        .authorize_action(&mut action)
        .unwrap();
}
