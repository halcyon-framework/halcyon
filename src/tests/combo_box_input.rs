use crate::core::event::{
    Event, EventPhase, KeyCode, KeyEvent, KeyboardAuthorityMode, Modifiers, TextInputEvent,
};
use crate::core::layout::Constraints;
use crate::core::math::Size;
use crate::core::theme::Theme;
use crate::core::widget::{EventContext, LayoutContext, Widget};
use crate::core::widget_tree::WidgetTree;
use crate::model::default_selection_resolver::DefaultSelectionResolver;
use crate::model::search_projection_harness::SearchProjectionHarness;
use crate::model::selection_resolver::{CommittedValue, OptionId, ResolverHandle};
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::utils::id::TreeWidgetId;
use crate::widgets::ComboBox;

struct Harness {
    combo: ComboBox,
    tree: WidgetTree,
    text_engine: FontManagerTextEngine,
}

impl Harness {
    fn new(labels: &[&str], search: bool, projection: bool) -> Self {
        let options: Vec<_> = labels
            .iter()
            .enumerate()
            .map(|(index, label)| (OptionId::from_raw(index as u64), *label))
            .collect();
        let mut combo = ComboBox::new(ResolverHandle::new(DefaultSelectionResolver::strict()));
        combo.set_options(&options);
        combo.set_type_to_search(search);
        if projection {
            combo.set_search_harness(SearchProjectionHarness::new(&options));
        }
        let mut tree = WidgetTree::new();
        let mut text_engine = FontManagerTextEngine::new();
        let theme = Theme::light();
        combo.layout(
            &mut LayoutContext::new(&mut tree, &mut text_engine, &theme),
            Constraints::tight(Size::new(240.0, 28.0)),
            &[],
        );
        let mut cx = event_context(&mut tree, &mut text_engine);
        combo.on_focus(&mut cx);
        combo.on_capture_enter(&mut cx);
        Self {
            combo,
            tree,
            text_engine,
        }
    }

    fn dispatch(&mut self, event: Event) {
        let mut cx = event_context(&mut self.tree, &mut self.text_engine);
        assert!(self.combo.handle_event(&mut cx, &event, EventPhase::Target));
    }

    fn text(&mut self, text: &str) {
        for character in text.chars() {
            self.dispatch(Event::Text(TextInputEvent {
                text: character.to_string(),
                modifiers: Modifiers::default(),
            }));
        }
    }

    fn key(&mut self, key_code: KeyCode) {
        self.dispatch(Event::Key(KeyEvent {
            key_code,

            physical_key: crate::core::event::PhysicalKeyCode::Unknown,
            is_down: true,
            is_repeat: false,
            modifiers: Modifiers::default(),
            text: None,
        }));
    }
}

fn event_context<'a>(
    tree: &mut WidgetTree,
    text_engine: &'a mut FontManagerTextEngine,
) -> EventContext<'a> {
    EventContext::new(
        TreeWidgetId::from_raw(1),
        tree as *mut WidgetTree,
        100,
        std::ptr::null_mut(),
        Some(text_engine),
        None,
        false,
        false,
        KeyboardAuthorityMode::Capture,
    )
}

#[test]
fn combo_box_text_input_updates_search_and_completion_without_leaving_typing() {
    for projection in [false, true] {
        let mut harness = Harness::new(&["other", "jki-node"], true, projection);

        harness.text("j");
        assert_eq!(harness.combo.input_text(), "j");
        assert_eq!(harness.combo.test_highlighted_label(), Some("jki-node"));
        assert_eq!(harness.combo.test_ghost_completion(), Some("ki-node"));

        harness.text("ki");
        assert_eq!(harness.combo.input_text(), "jki");
        assert_eq!(harness.combo.test_ghost_completion(), Some("-node"));
        assert_eq!(harness.combo.take_committed(), None);

        harness.key(KeyCode::Enter);
        assert_eq!(
            harness.combo.take_committed(),
            None,
            "a search hint must not turn strict InputConfirm into Selection"
        );
        assert_eq!(harness.combo.input_text(), "jki");
    }
}

#[test]
fn combo_box_option_list_jki_navigates_and_commits_without_typing() {
    let mut harness = Harness::new(&["Alpha", "Beta"], false, false);
    harness.key(KeyCode::Down);
    assert_eq!(harness.combo.test_highlighted_label(), Some("Alpha"));

    harness.text("j");
    assert_eq!(harness.combo.test_highlighted_label(), Some("Beta"));
    harness.text("k");
    assert_eq!(harness.combo.test_highlighted_label(), Some("Alpha"));
    assert_eq!(harness.combo.input_text(), "");

    harness.text("i");
    assert_eq!(
        harness.combo.take_committed(),
        Some(CommittedValue::ExistingOption(OptionId::from_raw(0)))
    );
    assert_eq!(harness.combo.input_text(), "Alpha");
}

#[test]
fn combo_box_typing_after_list_navigation_restores_text_input_zone() {
    let mut harness = Harness::new(&["other", "local-jki"], true, true);
    harness.key(KeyCode::Down);
    assert_eq!(harness.combo.test_highlighted_label(), Some("other"));

    harness.text("local-jki");
    assert_eq!(harness.combo.input_text(), "local-jki");
    assert_eq!(harness.combo.test_highlighted_label(), Some("local-jki"));
    assert_eq!(harness.combo.take_committed(), None);
}

#[test]
fn combo_box_loading_keeps_text_editing_without_local_search() {
    let mut harness = Harness::new(&["jki-node"], true, true);
    harness.combo.set_loading(true);

    harness.text("jki");
    assert_eq!(harness.combo.input_text(), "jki");
    assert_eq!(harness.combo.test_highlighted_label(), None);
    assert_eq!(harness.combo.test_ghost_completion(), None);
    assert_eq!(harness.combo.take_committed(), None);
}
