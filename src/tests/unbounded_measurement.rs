use crate::core::layout::Constraints;
use crate::core::widget::{LayoutContext, Widget};
use crate::core::widget_tree::WidgetTree;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::widgets::auxiliary_text::AuxiliaryText;
use crate::widgets::divider::Divider;
use crate::widgets::section_header::{SectionHeader, SectionHeaderEmphasis};
use crate::widgets::text_block::TextBlock;

fn unbounded_constraints() -> Constraints {
    Constraints {
        min_width: 0.0,
        max_width: f32::INFINITY,
        min_height: 0.0,
        max_height: f32::INFINITY,
    }
}

fn assert_finite_layout(widget: &mut dyn Widget) {
    let theme = crate::core::theme::Theme::dark();
    let mut tree = WidgetTree::new();
    let mut text_engine = FontManagerTextEngine::new();
    let mut cx = LayoutContext::new(&mut tree, &mut text_engine, &theme);
    let result = widget.layout(&mut cx, unbounded_constraints(), &[]);

    assert!(result.size.width.is_finite());
    assert!(result.size.height.is_finite());
    assert!(result.content_size.width.is_finite());
    assert!(result.content_size.height.is_finite());
}

#[test]
fn text_widgets_report_finite_size_under_unbounded_measurement() {
    let mut text_block = TextBlock::new("Transient UI surfaces");
    let mut auxiliary =
        AuxiliaryText::new("Modal routing and verified multi-window runtime state.");
    let mut section = SectionHeader::new("Overlays and Windows");

    assert_finite_layout(&mut text_block);
    assert_finite_layout(&mut auxiliary);
    assert_finite_layout(&mut section);
}

#[test]
fn section_header_subtle_emphasis_preserves_case_and_reduces_visual_weight() {
    let primary = SectionHeader::new("Client [client-local]");
    let subtle =
        SectionHeader::new("Client [client-local]").with_emphasis(SectionHeaderEmphasis::Subtle);

    assert_eq!(primary.emphasis(), SectionHeaderEmphasis::Primary);
    assert_eq!(primary.test_primary_text(), "CLIENT [CLIENT-LOCAL]");
    assert_eq!(subtle.emphasis(), SectionHeaderEmphasis::Subtle);
    assert_eq!(subtle.test_primary_text(), "Client [client-local]");
    assert!(
        subtle.test_resolved_primary_font_size(14.0)
            < primary.test_resolved_primary_font_size(14.0)
    );
}

#[test]
fn dividers_report_finite_size_under_unbounded_measurement() {
    let mut horizontal = Divider::horizontal();
    let mut vertical = Divider::vertical();

    assert_finite_layout(&mut horizontal);
    assert_finite_layout(&mut vertical);
}
