// SPEC-HAL-337 §2/§8 stage-4 tests: PropertyEditor ownership surface.
// INV-337-O1: one substrate instance per topology — handle identity holds
// through both constructors; mutations are visible through every path;
// injected substrates are never reconfigured by construction.

use std::{cell::RefCell, rc::Rc};

use crate::{
    engines::hierarchical::{HierarchicalTabularSubstrate, HtsOwnership, SharedHts},
    widgets::property_editor::PropertyEditor,
};

#[test]
fn internal_ownership_mints_and_exposes_handle() {
    let pe = PropertyEditor::new();
    assert_eq!(pe.ownership(), HtsOwnership::Internal);

    // The exposed handle is the widget's instance (INV-337-O1).
    let h = pe.hts_handle();
    assert!(Rc::ptr_eq(&h, &pe.hts_handle()));

    // The minted substrate has the unthemed 24-unit pitch.
    assert_eq!(h.borrow().row_height(), 24.0);
}

#[test]
fn external_ownership_shares_injected_instance() {
    let hts: SharedHts = Rc::new(RefCell::new(HierarchicalTabularSubstrate::new()));
    let pe = PropertyEditor::with_hts(Rc::clone(&hts));
    assert_eq!(pe.ownership(), HtsOwnership::External);
    assert!(Rc::ptr_eq(&pe.hts_handle(), &hts));
}

#[test]
fn widget_mutation_visible_via_handle() {
    // Widget builder API routes through the CMS-held handle; the injected
    // handle observes it (INV-337-O1 — with_handle threads ONE instance).
    let hts: SharedHts = Rc::new(RefCell::new(HierarchicalTabularSubstrate::new()));
    let mut pe = PropertyEditor::with_hts(Rc::clone(&hts));

    let rev_before = hts.borrow().revision();
    pe.add_name_column("Name");
    assert!(hts.borrow().revision() > rev_before);
}

#[test]
fn injected_substrate_not_reconfigured() {
    // Construction leaves the supplied substrate's pitch alone.
    let hts: SharedHts = Rc::new(RefCell::new(HierarchicalTabularSubstrate::new()));
    hts.borrow_mut().set_row_height(32.0);

    let _pe = PropertyEditor::with_hts(Rc::clone(&hts));
    assert_eq!(hts.borrow().row_height(), 32.0);
}

#[test]
fn desktop_data_property_editor_preserves_an_equal_authored_height() {
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            icons::builtin_registry,
            layout::Constraints,
            math::Size,
            theme::{DensityMode, Theme},
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::scroll_area::ScrollArea,
    };

    for explicit in [false, true] {
        let mut editor = PropertyEditor::new();
        editor.add_name_column("Name");
        editor.add_value_column("Value");
        let hts = editor.hts_handle();
        if explicit {
            hts.borrow_mut().set_row_height(24.0);
        }

        let body_widget = editor.create_body_widget();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(editor), None, 0);
        let scroll = tree.add_child(root, Box::new(ScrollArea::new_unwired()), None, 0);
        let body = tree.add_child(scroll, Box::new(body_widget), None, 0);
        tree.node_mut(scroll)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);
        let mut frames = RetainedSceneTestHarness::new();
        let mut text = FontManagerTextEngine::new();
        let icons = builtin_registry();
        let bounds = Constraints::tight(Size::new(320.0, 130.0));
        let mut previous = Theme::light();
        for (next, band, pitch) in [
            (Theme::dark_with_density(DensityMode::Compact), 22.0, 20.0),
            (Theme::dark(), 26.0, 24.0),
            (Theme::dark_with_density(DensityMode::Comfortable), 30.0, 28.0),
            (Theme::light(), 24.0, 24.0),
        ] {
            tree.invalidate_theme(root, &previous, &next);
            frames.frame(&mut tree, root, bounds, &next, &mut text, &icons);
            assert_eq!(tree.get_rect(scroll).unwrap().y, band);
            assert_eq!(tree.get_rect(body).unwrap().height, 130.0 - band);
            assert_eq!(hts.borrow().row_height(), if explicit { 24.0 } else { pitch });
            let widget = tree.node(root).unwrap().widget().as_any().downcast_ref::<PropertyEditor>().unwrap();
            assert!(Rc::ptr_eq(&widget.hts_handle(), &hts));
            previous = next;
        }
    }
}
