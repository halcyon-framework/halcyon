use super::*;
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        composition::{document_tabs, mount},
        event::{InteractionDomains, WindowId},
        icons::builtin_registry,
        layout::{Alignment, EdgeInsets},
        theme::Theme,
        widget_tree::WidgetTree,
    },
    model::tab_bar::{tab_bar_sink, tab_reorder_sink},
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{button::Button, flex::Flex},
};

fn entries() -> TabEntries {
    let mut entries = vec![
        TabEntry::new(TabId(1), "First destination"),
        TabEntry::new(TabId(2), "Second destination"),
        TabEntry::new(TabId(3), "Third"),
    ];
    entries[0].description = Some("First destination · Ctrl+1".into());
    entries[1].description = Some("Second destination · Ctrl+2".into());
    entries[2].description = Some(" \t ".into());
    TabEntries::try_new(entries).unwrap()
}

#[test]
fn tab_bar_entry_hints_follow_layout_offsets_clips_and_retained_projection() {
    for theme in [Theme::dark(), Theme::light()] {
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Flex::column().with_align_items(Alignment::Start).with_padding(EdgeInsets {
                    left:   13.25,
                    top:    7.5,
                    right:  11.75,
                    bottom: 0.0,
                })),
                None,
                0,
            );
            let sink = tab_bar_sink();
            let mut bar = TabBar::new(sink.clone()).with_axis(axis).with_entry_hints(true);
            bar.set_entries(entries());
            let node = tree.add_child(root, Box::new(bar), None, 0);
            let handle = tree.widget_handle::<TabBar>(node).unwrap();
            let owner = tree.widget_id_for_node(node).unwrap();
            let mut text = FontManagerTextEngine::new();
            let mut harness = RetainedSceneTestHarness::new_at_scale(1.25);
            let icons = builtin_registry();
            let domains = InteractionDomains::new();
            let offer = Constraints::tight(Size::new(204.5, 65.5));
            let frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine| {
                harness.frame_with_appearance(tree, root, offer, &theme, text, &icons, &domains, WindowId::PRIMARY)
            };
            let assert_regions = |tree: &WidgetTree, tips: &[crate::model::tooltip::TooltipTrigger]| {
                let rect = tree.get_absolute_paint_rect(node).unwrap();
                assert_eq!((rect.x, rect.y), (13.25, 7.5));
                let expected = tree
                    .read_widget(&handle, |bar| {
                        bar.tabs
                            .iter()
                            .zip(&bar.primary_rects)
                            .filter_map(|(entry, primary)| {
                                let description = entry.description.as_ref().filter(|value| !value.trim().is_empty())?;
                                let visible = primary.translate(rect.x - bar.scroll_x, rect.y - bar.scroll_y).intersection(&rect)?;
                                (visible.width > 0.0 && visible.height > 0.0).then(|| (visible, description.clone()))
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap();
                assert_eq!(tips.len(), expected.len());
                for (tip, (region, text)) in tips.iter().zip(expected) {
                    assert_eq!(tip.widget_id, owner);
                    assert_eq!(tip.trigger_rect, region);
                    assert_eq!(tip.content, TooltipPayload::Text(text));
                    assert_eq!(region.intersection(&rect), Some(region));
                }
                for pair in tips.windows(2) {
                    assert!(!pair[0].trigger_rect.intersects(&pair[1].trigger_rect));
                }
            };
            let initial = frame(&mut tree, &mut harness, &mut text);
            assert_regions(&tree, &initial.tooltip_triggers);
            assert!(!initial.tooltip_triggers.is_empty());
            let fragment = harness.local_fragment(owner).unwrap();
            let idle = frame(&mut tree, &mut harness, &mut text);
            assert!(!idle.scene_built && !idle.needs_next_frame);
            assert_regions(&tree, &idle.tooltip_triggers);
            assert!(std::sync::Arc::ptr_eq(&fragment, &harness.local_fragment(owner).unwrap()));

            tree.update_widget(&handle, |bar, effects| {
                match axis {
                    Axis::Horizontal => bar.scroll_x = 75.25,
                    Axis::Vertical => bar.scroll_y = 16.25,
                }
                effects.invalidate_paint();
            })
            .unwrap();
            let scrolled = frame(&mut tree, &mut harness, &mut text);
            assert_regions(&tree, &scrolled.tooltip_triggers);
            assert_ne!(initial.tooltip_triggers[0].trigger_rect, scrolled.tooltip_triggers[0].trigger_rect);

            tree.update_widget(&handle, |bar, effects| {
                let mut replacement = TabEntry::new(TabId(2), "Replacement");
                replacement.description = Some("Current replacement only".into());
                bar.set_entries(TabEntries::try_new(vec![replacement]).unwrap());
                effects.invalidate_layout();
            })
            .unwrap();
            let replaced = frame(&mut tree, &mut harness, &mut text);
            assert_regions(&tree, &replaced.tooltip_triggers);
            assert_eq!(replaced.tooltip_triggers.len(), 1);
            assert_eq!(replaced.tooltip_triggers[0].content, TooltipPayload::Text("Current replacement only".into()));
            assert_eq!(sink.take(), None, "publication never selects a tab");
            tree.remove_node(node);
            assert!(frame(&mut tree, &mut harness, &mut text).tooltip_triggers.is_empty());
        }
    }
}

#[test]
fn tab_bar_entry_hints_are_opt_in_and_exclude_real_close_and_reorder_regions() {
    let theme = Theme::dark();
    let icons = builtin_registry();
    let domains = InteractionDomains::new();
    let mut text = FontManagerTextEngine::new();
    for enabled in [false, true] {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Start)), None, 0);
        let sink = tab_bar_sink();
        let mut bar = TabBar::new(sink.clone()).with_reorder_sink(tab_reorder_sink());
        if enabled {
            bar = bar.with_entry_hints(true);
        }
        bar.set_entries(entries());
        let mut mounted = mount(&mut tree, root, document_tabs(bar, vec![(TabId(1), Button::with_text("Close"))]).unwrap()).unwrap();
        let close = tree.resolve_widget(&mounted.close_handle(TabId(1)).unwrap()).unwrap();
        let node = tree.parent(close).unwrap();
        let handle = tree.widget_handle::<TabBar>(node).unwrap();
        let mut harness = RetainedSceneTestHarness::new();
        let offer = Constraints::tight(Size::new(210.0, 40.0));
        let frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine| {
            harness.frame_with_appearance(tree, root, offer, &theme, text, &icons, &domains, WindowId::PRIMARY)
        };
        let initial = frame(&mut tree, &mut harness, &mut text);
        if !enabled {
            assert!(initial.tooltip_triggers.is_empty());
            continue;
        }
        let tip = &initial.tooltip_triggers[0];
        let suffix = tree.get_absolute_paint_rect(close).unwrap();
        assert!(tip.trigger_rect.right() <= suffix.x);
        assert!(!tip.trigger_rect.intersects(&suffix));
        tree.update_widget(&handle, |bar, effects| {
            bar.reorder = Some(ReorderPress {
                pointer:     crate::core::event::PointerId::MOUSE,
                source:      TabId(1),
                dragging:    true,
                cancelled:   false,
                destination: Some(Some(TabId(2))),
                grip:        10.0,
                current_x:   30.0,
            });
            assert!(bar.reorder_preview_active());
            effects.invalidate_paint();
        })
        .unwrap();
        assert!(frame(&mut tree, &mut harness, &mut text).tooltip_triggers.is_empty());
        mounted.project(&mut tree, TabEntries::try_new(vec![]).unwrap(), &[], vec![]).unwrap();
        assert!(frame(&mut tree, &mut harness, &mut text).tooltip_triggers.is_empty());
        assert_eq!(sink.take(), None);
    }
}
