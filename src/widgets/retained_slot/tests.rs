use super::*;
use crate::{
    core::{
        app::{EngineTicker, layout_tree},
        event::FocusManager,
        rect_authority::LayoutAuthorityGuard,
        theme::Theme,
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{flex::Flex, text_field::TextField},
};
use std::{cell::Cell, rc::Rc};

#[test]
fn retained_slot_preserves_child_draft_extent_and_structural_eligibility() {
    let visible = Rc::new(Cell::new(true));
    let read = visible.clone();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let slot = tree.add_child(root, Box::new(RetainedSlot::new().with_visibility(move || read.get())), None, 0);
    let field = tree.add_child(slot, Box::new(TextField::new().with_text("3.")), None, 0);
    let identity = tree.widget_id_for_node(field).unwrap();
    let mut text = FontManagerTextEngine::new();
    let mut ticker = EngineTicker::new(web_time::Instant::now());
    for theme in [Theme::dark(), Theme::light()] {
        for shown in [true, false, true] {
            visible.set(shown);
            tree.mark_layout_dirty(slot);
            ticker.begin_frame();
            {
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(&mut tree, root, Constraints::tight(Size::new(280.0, 160.0)), &theme, &mut text, None);
            }
            let mut focus = FocusManager::new();
            focus.rebuild_focus_chain(&tree, root);
            assert_eq!(focus.focus_chain().contains(&identity), shown);
            let slot_widget = tree.node(slot).unwrap().widget();
            assert_eq!(slot_widget.clip_bounds().is_none(), shown);
            assert!(!slot_widget.hit_testable());
            assert_eq!(tree.node(field).unwrap().widget().as_any().downcast_ref::<TextField>().unwrap().text(), "3.");
            assert_eq!(tree.widget_id_for_node(field), Some(identity));
            if shown {
                assert!(tree.get_content_size(slot).unwrap().height > 0.0);
            } else {
                assert_eq!(tree.get_rect(field).unwrap(), RectF::zero());
                assert_eq!(tree.get_content_size(slot).unwrap(), Size::zero());
            }
        }
    }
}

#[test]
fn retained_slot_empty_hidden_minimum_and_natural_content_are_independent() {
    let theme = Theme::default();
    let mut tree = WidgetTree::new();
    let mut text = FontManagerTextEngine::new();
    let mut slot = RetainedSlot::new();
    let result = slot.layout(&mut LayoutContext::new(&mut tree, &mut text, &theme), Constraints::tight(Size::new(100.0, 30.0)), &[]);
    assert_eq!(result.size, Size::new(100.0, 30.0));
    assert_eq!(result.content_size, Size::zero());
    assert_eq!(slot.clip_bounds(), Some(RectF::zero()));

    let root = tree.create_root(Box::new(RetainedSlot::new().with_visibility(|| false)), None, 0);
    let child = tree.add_child(root, Box::new(TextField::new().with_text("kept")), None, 0);
    let _layout = LayoutAuthorityGuard::enter();
    let mut cx = LayoutContext::new(&mut tree, &mut text, &theme);
    let result = cx.layout_child_full(root, Constraints::new(100.0, 200.0, 30.0, 80.0));
    assert_eq!(result.size, Size::new(100.0, 30.0));
    assert_eq!(result.content_size, Size::zero());
    assert_eq!(cx.tree.get_rect(child), Some(RectF::zero()));
}
