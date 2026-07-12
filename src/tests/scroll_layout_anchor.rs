use crate::core::app::post_layout_resolve_scroll_anchors;
use crate::core::event::ScrollAlign;
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::rect_authority::LayoutAuthorityGuard;
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::utils::id::WidgetInternalId;
use crate::widgets::scroll_area::{LayoutScrollAnchorIntent, ScrollArea};

struct AnchorTestWidget {
    id: WidgetInternalId,
}

impl AnchorTestWidget {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
        }
    }
}

impl WidgetDowncast for AnchorTestWidget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for AnchorTestWidget {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::zero()))
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}

fn build_tree(
    content_height: f32,
    scroll_y: f32,
    region_y: f32,
    region_height: f32,
) -> (WidgetTree, NodeId, NodeId, NodeId) {
    let mut tree = WidgetTree::new();
    let scroll_id = tree.create_root(Box::new(ScrollArea::new(NodeId(1))), None, 0);
    let region_id = tree.add_child(scroll_id, Box::new(AnchorTestWidget::new()), None, 0);
    let anchor_id = tree.add_child(region_id, Box::new(AnchorTestWidget::new()), None, 0);

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(scroll_id, RectF::new(0.0, 0.0, 300.0, 200.0));
        tree.set_rect(region_id, RectF::new(0.0, region_y, 300.0, region_height));
        tree.set_rect(anchor_id, RectF::new(0.0, 0.0, 300.0, 24.0));
    }

    let scroll = tree
        .node_mut(scroll_id)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap();
    scroll.test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, content_height),
    );
    scroll.jump_to_y(scroll_y);

    (tree, scroll_id, region_id, anchor_id)
}

fn scroll(tree: &WidgetTree, scroll_id: NodeId) -> &ScrollArea {
    tree.node(scroll_id)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<ScrollArea>()
        .unwrap()
}

fn scroll_mut(tree: &mut WidgetTree, scroll_id: NodeId) -> &mut ScrollArea {
    tree.node_mut(scroll_id)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
}

#[test]
fn collapse_preserves_header_with_transient_tail_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);

    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 450.0),
    );

    post_layout_resolve_scroll_anchors(&mut tree);

    let scroll = scroll(&tree, scroll_id);
    assert!((scroll.target_scroll_y() - 250.0).abs() < 0.01);
    assert!((scroll.test_tail_slack_y() - 150.0).abs() < 0.01);
    assert!((scroll.visual_scroll_y() - 400.0).abs() < 0.01);
    assert!((scroll.content_extent_height() - 450.0).abs() < 0.01);
}

#[test]
fn expand_minimally_reveals_region_without_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(450.0, 250.0, 300.0, 24.0);

    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::ExpandRevealRegion,
    ));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 300.0, 300.0, 200.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 550.0),
    );

    post_layout_resolve_scroll_anchors(&mut tree);

    let scroll = scroll(&tree, scroll_id);
    assert!((scroll.target_scroll_y() - 300.0).abs() < 0.01);
    assert!(scroll.test_tail_slack_y().abs() < 0.01);
    assert!((scroll.visual_scroll_y() - 300.0).abs() < 0.01);
}

#[test]
fn content_growth_absorbs_slack_without_moving_effective_offset() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 450.0),
    );
    post_layout_resolve_scroll_anchors(&mut tree);

    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 550.0),
    );
    assert!((scroll(&tree, scroll_id).target_scroll_y() - 350.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).test_tail_slack_y() - 50.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 400.0).abs() < 0.01);

    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 600.0),
    );
    assert!((scroll(&tree, scroll_id).target_scroll_y() - 400.0).abs() < 0.01);
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 400.0).abs() < 0.01);
}

#[test]
fn committed_programmatic_scroll_retires_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 450.0),
    );
    post_layout_resolve_scroll_anchors(&mut tree);

    scroll_mut(&mut tree, scroll_id).scroll_to_y(200.0);
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 250.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).target_scroll_y() - 200.0).abs() < 0.01);
}

#[test]
fn collapse_with_true_range_available_needs_no_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(1_000.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 850.0),
    );
    post_layout_resolve_scroll_anchors(&mut tree);

    assert!((scroll(&tree, scroll_id).target_scroll_y() - 400.0).abs() < 0.01);
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
}

#[test]
fn oversized_expand_keeps_header_at_scrollport_top_without_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 24.0);
    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::ExpandRevealRegion,
    ));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 500.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 900.0),
    );
    post_layout_resolve_scroll_anchors(&mut tree);

    assert!((scroll(&tree, scroll_id).target_scroll_y() - 400.0).abs() < 0.01);
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
}

#[test]
fn slack_does_not_change_true_extent_or_max_scroll() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 450.0),
    );
    post_layout_resolve_scroll_anchors(&mut tree);

    let scroll = scroll(&tree, scroll_id);
    assert!((scroll.content_extent_height() - 450.0).abs() < 0.01);
    assert!((scroll.test_max_scroll_y() - 250.0).abs() < 0.01);
    assert!((scroll.target_scroll_y() - 250.0).abs() < 0.01);
    assert!((scroll.visual_scroll_y() - 400.0).abs() < 0.01);
    assert!((Widget::scroll_offset(scroll).unwrap().1 - 400.0).abs() < 0.01);
}

#[test]
fn no_op_focus_reveal_preserves_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 450.0),
    );
    post_layout_resolve_scroll_anchors(&mut tree);

    scroll_mut(&mut tree, scroll_id)
        .resolve_reveal_rect(RectF::new(0.0, 410.0, 100.0, 20.0), ScrollAlign::Nearest);
    assert!((scroll(&tree, scroll_id).test_tail_slack_y() - 150.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 400.0).abs() < 0.01);
}

#[test]
fn viewport_resize_retires_slack() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 450.0),
    );
    post_layout_resolve_scroll_anchors(&mut tree);
    assert!(scroll(&tree, scroll_id).test_tail_slack_y() > 0.0);

    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(320.0, 200.0),
        Size::new(320.0, 200.0),
        Size::new(320.0, 450.0),
    );
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 250.0).abs() < 0.01);
}

#[test]
fn top_prepend_and_trim_compensate_preserved_effective_offset_once() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 450.0),
    );
    post_layout_resolve_scroll_anchors(&mut tree);

    scroll_mut(&mut tree, scroll_id).prepend_content_height(50.0);
    assert!((scroll(&tree, scroll_id).target_scroll_y() - 300.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).test_tail_slack_y() - 150.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 450.0).abs() < 0.01);

    scroll_mut(&mut tree, scroll_id).trim_content_top(30.0);
    assert!((scroll(&tree, scroll_id).target_scroll_y() - 270.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).test_tail_slack_y() - 150.0).abs() < 0.01);
    assert!((scroll(&tree, scroll_id).visual_scroll_y() - 420.0).abs() < 0.01);
}

#[test]
fn active_scroll_motion_rejects_transaction_without_mutation() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    scroll_mut(&mut tree, scroll_id).scroll_to_y(350.0);

    assert!(!tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));
    assert!(!scroll(&tree, scroll_id).test_has_pending_layout_anchor());
    assert!((scroll(&tree, scroll_id).target_scroll_y() - 350.0).abs() < 0.01);
}

#[test]
fn missing_anchor_cancels_pending_transaction_cleanly() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));
    tree.remove_node(anchor_id);

    post_layout_resolve_scroll_anchors(&mut tree);
    assert!(!scroll(&tree, scroll_id).test_has_pending_layout_anchor());
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
}

#[test]
fn layout_transaction_retires_ordinary_anchor_authority() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    scroll_mut(&mut tree, scroll_id).set_anchor_at_viewport_y(42, 10.0);
    assert!(scroll(&tree, scroll_id).test_has_ordinary_anchor());

    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));
    assert!(!scroll(&tree, scroll_id).test_has_ordinary_anchor());
    assert!(scroll(&tree, scroll_id).test_has_pending_layout_anchor());
}

#[test]
fn horizontal_overlay_occlusion_reduces_expand_reveal_height() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(450.0, 250.0, 300.0, 24.0);
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 188.0),
        Size::new(300.0, 450.0),
    );
    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::ExpandRevealRegion,
    ));

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 300.0, 300.0, 180.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 188.0),
        Size::new(300.0, 550.0),
    );
    post_layout_resolve_scroll_anchors(&mut tree);

    assert!((scroll(&tree, scroll_id).target_scroll_y() - 292.0).abs() < 0.01);
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
}

#[test]
fn resize_between_request_and_resolution_cancels_transaction() {
    let (mut tree, scroll_id, region_id, anchor_id) = build_tree(600.0, 400.0, 400.0, 200.0);
    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));

    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(320.0, 200.0),
        Size::new(320.0, 200.0),
        Size::new(320.0, 450.0),
    );
    post_layout_resolve_scroll_anchors(&mut tree);

    assert!(!scroll(&tree, scroll_id).test_has_pending_layout_anchor());
    assert!(scroll(&tree, scroll_id).test_tail_slack_y().abs() < 0.01);
}

#[test]
fn nested_scroll_areas_mutate_only_nearest_owner() {
    let mut tree = WidgetTree::new();
    let outer_id = tree.create_root(Box::new(ScrollArea::new(NodeId(1))), None, 0);
    let outer_content = tree.add_child(outer_id, Box::new(AnchorTestWidget::new()), None, 0);
    let inner_id = tree.add_child(outer_content, Box::new(ScrollArea::new(NodeId(3))), None, 0);
    let region_id = tree.add_child(inner_id, Box::new(AnchorTestWidget::new()), None, 0);
    let anchor_id = tree.add_child(region_id, Box::new(AnchorTestWidget::new()), None, 0);

    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(outer_id, RectF::new(0.0, 0.0, 300.0, 200.0));
        tree.set_rect(outer_content, RectF::new(0.0, 0.0, 300.0, 1_000.0));
        tree.set_rect(inner_id, RectF::new(0.0, 100.0, 300.0, 200.0));
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 200.0));
        tree.set_rect(anchor_id, RectF::new(0.0, 0.0, 300.0, 24.0));
    }

    scroll_mut(&mut tree, outer_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 1_000.0),
    );
    scroll_mut(&mut tree, outer_id).jump_to_y(100.0);
    scroll_mut(&mut tree, inner_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 600.0),
    );
    scroll_mut(&mut tree, inner_id).jump_to_y(400.0);

    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, inner_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 450.0),
    );
    post_layout_resolve_scroll_anchors(&mut tree);

    assert!((scroll(&tree, outer_id).target_scroll_y() - 100.0).abs() < 0.01);
    assert!(scroll(&tree, outer_id).test_tail_slack_y().abs() < 0.01);
    assert!((scroll(&tree, inner_id).target_scroll_y() - 250.0).abs() < 0.01);
    assert!((scroll(&tree, inner_id).test_tail_slack_y() - 150.0).abs() < 0.01);
}

#[test]
fn content_owned_vertical_translation_consumes_effective_offset_once() {
    let mut tree = WidgetTree::new();
    let scroll_id = tree.create_root(
        Box::new(ScrollArea::new(NodeId(1)).with_content_owned_vertical_translation()),
        None,
        0,
    );
    let region_id = tree.add_child(scroll_id, Box::new(AnchorTestWidget::new()), None, 0);
    let anchor_id = tree.add_child(region_id, Box::new(AnchorTestWidget::new()), None, 0);
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(scroll_id, RectF::new(0.0, 0.0, 300.0, 200.0));
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 200.0));
        tree.set_rect(anchor_id, RectF::new(0.0, 0.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 600.0),
    );
    scroll_mut(&mut tree, scroll_id).jump_to_y(400.0);
    assert!(tree.begin_layout_scroll_anchor(
        anchor_id,
        region_id,
        LayoutScrollAnchorIntent::CollapsePreserveHeader,
    ));
    {
        let _authority = LayoutAuthorityGuard::enter();
        tree.set_rect(region_id, RectF::new(0.0, 400.0, 300.0, 24.0));
    }
    scroll_mut(&mut tree, scroll_id).test_set_final_layout_anchor_metrics(
        Size::new(300.0, 200.0),
        Size::new(300.0, 200.0),
        Size::new(300.0, 450.0),
    );
    post_layout_resolve_scroll_anchors(&mut tree);

    let scroll = scroll(&tree, scroll_id);
    assert!((scroll.visual_scroll_y() - 400.0).abs() < 0.01);
    assert!(Widget::scroll_offset(scroll).unwrap().1.abs() < 0.01);
}
