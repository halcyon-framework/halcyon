use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{Point, RectF, Size};
use halcyon::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::{NodeId, WidgetTree};
use halcyon::model::tooltip::TooltipPayload;
use halcyon::model::tutorial::{
    TutorialCommand, TutorialController, TutorialDefinition, TutorialStep, TutorialStepId,
};
use halcyon::utils::id::{TreeWidgetId, WidgetInternalId};
use halcyon::widgets::tooltip_surface::TooltipSurface;

const NEXT: &str = "next";
const STEPS: [(&str, &str); 6] = [
    ("1/6   Pick a project to filter tasks.", "project-changed"),
    ("2/6   Search, filter by status or date, and sort.", "filter-or-sort-changed"),
    ("3/6   Use New task to add a task.", "task-created"),
    ("4/6   Double-click a task to edit. Apply or Cancel.", "inspector-edits-settled"),
    ("5/6   Table checks save now. Inspector needs Apply.", "completion-committed"),
    ("6/6   Right-click a task for its commands.", "task-menu-opened"),
];

#[derive(Clone, Copy)]
pub(super) enum TourAction {
    Project,
    FilterOrSort,
    Created,
    Edited,
    Completed,
    Context,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TourControls {
    Start,
    Next,
    Finish,
}

pub(super) struct TodoTour {
    controller: TutorialController,
    instruction: Option<(TutorialStepId, Point, TooltipPayload)>,
    pub(super) obscured: bool,
}

impl TodoTour {
    pub(super) fn new() -> Self {
        let definition = TutorialDefinition::new(STEPS.into_iter().enumerate().map(|(i, (text, signal))| {
            TutorialStep {
                id: TutorialStepId(i as u32),
                payload: TooltipPayload::Text(text.into()),
                // The live target supplies the actual placement before paint.
                anchor: Point::zero(),
                advance_signals: vec![NEXT.into(), signal.into()],
            }
        }).collect());
        Self { controller: TutorialController::new(definition), instruction: None, obscured: false }
    }

    fn apply(&mut self, command: Option<TutorialCommand>) -> bool {
        self.instruction = match command {
            Some(TutorialCommand::Show { step_id, anchor, payload }) => Some((step_id, anchor, payload)),
            Some(TutorialCommand::Hide) => None,
            None => return false,
        };
        true
    }

    pub(super) fn start(&mut self) {
        let command = self.controller.start();
        self.apply(command);
    }

    pub(super) fn next(&mut self) {
        let command = self.controller.signal(NEXT);
        self.apply(command);
    }

    pub(super) fn end(&mut self) {
        let command = self.controller.dismiss();
        self.apply(command);
    }

    pub(super) fn signal(&mut self, action: TourAction) -> bool {
        let command = self.controller.signal(STEPS[action as usize].1);
        self.apply(command)
    }

    pub(super) fn controls(&self) -> TourControls {
        match self.controller.current_step_id() {
            None => TourControls::Start,
            Some(step) if step.0 as usize + 1 == STEPS.len() => TourControls::Finish,
            Some(_) => TourControls::Next,
        }
    }

    pub(super) fn place(
        &self,
        tree: &mut WidgetTree,
        hint: NodeId,
        viewport: NodeId,
        targets: [NodeId; 6],
    ) {
        let state = self.instruction.as_ref().and_then(|(step, anchor, payload)| {
            (!self.obscured).then(|| (targets[step.0 as usize], *anchor, payload))
        });
        let geometry_pending = tree.node(viewport).is_some_and(|node| node.dirty_layout);
        let current_geometry = state.and_then(|(target, _, _)| HintGeometry::read(tree, viewport, target, hint));
        let view = super::super::views::mounted_mut::<TourHint>(tree, hint);
        let target = state.map(|(target, _, _)| target);
        let step = state.and(self.controller.current_step_id());
        let changed = view.target != target || view.step != step;
        if changed {
            view.target = target;
            view.step = step;
            view.payload = state.map(|(_, _, payload)| payload.clone());
        }
        let geometry_changed = view.geometry != current_geometry;
        view.geometry = current_geometry;
        if changed || geometry_changed || (target.is_some() && geometry_pending) {
            tree.mark_paint_dirty(hint);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct HintGeometry {
    anchor: RectF,
    viewport: RectF,
    scroll: (f32, f32),
}

impl HintGeometry {
    fn read(tree: &WidgetTree, viewport: NodeId, target: NodeId, hint: NodeId) -> Option<Self> {
        let rect = |node| {
            let (x, y) = tree.cumulative_scroll_offset(node);
            Some(tree.get_absolute_paint_rect(node)?.translate(-x, -y))
        };
        let viewport = rect(viewport)?.intersection(&rect(tree.root()?)?)?;
        let mut anchor = rect(target)?.intersection(&viewport)?;
        let mut ancestor = tree.parent(target);
        while let Some(node) = ancestor {
            let mounted = tree.node(node)?;
            if mounted.widget().scroll_offset().is_some() {
                anchor = anchor.intersection(&rect(node)?)?;
            }
            ancestor = mounted.parent();
        }
        if anchor.width <= 0.0 || anchor.height <= 0.0 {
            return None;
        }
        Some(Self { anchor, viewport, scroll: tree.cumulative_scroll_offset(hint) })
    }

    fn origin(self, width: f32, height: f32) -> Option<Point> {
        let inset = 4.0;
        let left = self.viewport.x + inset;
        let right = self.viewport.right() - inset;
        let top = self.viewport.y + inset;
        let bottom = self.viewport.bottom() - inset;
        if width > right - left || height > bottom - top {
            return None;
        }
        if self.anchor.height > 2.0 * height {
            let beside = self.anchor.right() + inset;
            let before = self.anchor.x - width - inset;
            let x = if beside + width <= right {
                Some(beside)
            } else if before >= left {
                Some(before)
            } else {
                None
            };
            if let Some(x) = x {
                let y = self.anchor.y.clamp(top, bottom - height);
                return Some(Point::new(x + self.scroll.0, y + self.scroll.1));
            }
        }
        let below = self.anchor.bottom() + inset;
        let above = self.anchor.y - height - inset;
        let x = self.anchor.x.clamp(left, right - width);
        let y = if below + height <= bottom {
            below
        } else if above >= top {
            above
        } else {
            return None;
        };
        Some(Point::new(x + self.scroll.0, y + self.scroll.1))
    }
}

/// Keeps the existing informational surface in the header's overlay traversal.
/// The zero-width leaf has no hit region and takes no horizontal room.
pub(super) struct TourHint {
    id: WidgetInternalId,
    viewport: NodeId,
    target: Option<NodeId>,
    step: Option<TutorialStepId>,
    geometry: Option<HintGeometry>,
    payload: Option<TooltipPayload>,
}

impl TourHint {
    pub(super) fn new(viewport: NodeId) -> Self {
        Self {
            id: WidgetInternalId::new(), viewport, target: None, step: None,
            geometry: None, payload: None,
        }
    }
}

impl WidgetDowncast for TourHint {
    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

impl Widget for TourHint {
    fn layout(&mut self, _cx: &mut LayoutContext<'_>, _: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(Size::new(0.0, 1.0))
    }

    fn paint(&self, _: &mut PaintContext<'_>, _: RectF, _: &[NodeId]) {}

    fn paint_overlay(&self, cx: &mut PaintContext<'_>, _rect: RectF, id: TreeWidgetId) {
        let Some(node) = cx.tree.find_node_by_widget_id(id) else { return };
        let geometry = self.target.and_then(|target| HintGeometry::read(cx.tree, self.viewport, target, node));
        let (Some(geometry), Some(payload)) = (geometry, &self.payload) else { return };
        let TooltipPayload::Text(text) = payload;
        let run = cx.text_engine.shape(text, cx.theme.typography.font_size);
        // Reserve room for the tooltip frame around the shaped single line.
        let Some(point) = geometry.origin(run.width + 20.0, run.height + 12.0) else { return };
        TooltipSurface::paint_standalone(cx, point, payload);
    }

    fn id(&self) -> WidgetInternalId { self.id }
    fn hit_testable(&self) -> bool { false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn tour_paint_preserves_state_and_matches_the_existing_tooltip_surface() {
        use halcyon::core::animation::Timeline;
        use halcyon::core::app::layout_tree;
        use halcyon::core::event::KeyboardAuthorityMode;
        use halcyon::core::icon::IconRegistry;
        use halcyon::core::layout_transition::InterpolatedVisualRects;
        use halcyon::core::rect_authority::{LayoutAuthorityGuard, PaintAuthorityGuard};
        use halcyon::core::scene::SceneBuilder;
        use halcyon::core::text_engine::TextEngine;
        use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
        use halcyon::prelude::{Button, Flex};

        let theme = super::super::super::app::todo_theme(false);
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let target = tree.add_child(root, Box::new(Button::with_text("New task")), None, 0);
        let hint = tree.add_child(root, Box::new(TourHint::new(root)), None, 0);
        {
            let _layout = LayoutAuthorityGuard::enter();
            layout_tree(&mut tree, root, Constraints::tight(Size::new(720.0, 180.0)),
                &theme, &mut text, None);
        }
        let mut tour = TodoTour::new();
        tour.start();
        tour.next();
        tour.next();
        tour.place(&mut tree, hint, root, [target; 6]);
        let view = tree.node(hint).unwrap().widget().as_any().downcast_ref::<TourHint>().unwrap();
        let geometry = view.geometry;
        let payload = view.payload.clone().unwrap();
        let TooltipPayload::Text(caption) = &payload;
        let run = text.shape(caption, theme.typography.font_size);
        let point = geometry.unwrap().origin(run.width + 20.0, run.height + 12.0).unwrap();
        let mut reference = TooltipSurface::new();
        reference.set_content(payload);
        reference.set_anchor(point);
        reference.set_visible(true);
        let icons = IconRegistry::new(&[]);
        let timeline = Timeline::new();
        let interpolated = InterpolatedVisualRects::new();
        let id = tree.widget_id_for_node(hint).unwrap();
        let rect = tree.get_absolute_paint_rect(hint).unwrap();
        for scale in [1.0, 2.0] {
            let mut paint = |widget: &dyn Widget| {
                let mut scene = SceneBuilder::with_scale_factor(scale);
                let mut regions = Vec::new();
                let mut triggers = Vec::new();
                {
                    let _paint = PaintAuthorityGuard::enter();
                    let mut cx = PaintContext::new(&tree, &mut scene, &theme, &mut text, &icons,
                        0, &timeline, &interpolated, &mut regions, &mut triggers, scale, None,
                        KeyboardAuthorityMode::Navigation);
                    widget.paint_overlay(&mut cx, rect, id);
                }
                assert!(regions.is_empty());
                assert!(triggers.is_empty());
                format!("{:?}", scene.build().root)
            };
            let expected = paint(&reference);
            assert_eq!(paint(view), expected);
            assert_eq!(paint(view), expected);
            assert!(view.geometry == geometry);
        }
        tree.node_mut(hint).unwrap().dirty_paint = false;
        tour.place(&mut tree, hint, root, [target; 6]);
        assert!(!tree.node(hint).unwrap().dirty_paint);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn tour_placement_tracks_resize_scroll_and_target_lifetime() {
        use halcyon::core::animation::Timeline;
        use halcyon::core::app::{EngineTicker, layout_tree};
        use halcyon::core::event::KeyboardAuthorityMode;
        use halcyon::core::icon::IconRegistry;
        use halcyon::core::layout_transition::InterpolatedVisualRects;
        use halcyon::core::rect_authority::{
            LayoutAuthorityGuard, PaintAuthorityGuard, UpdateAuthorityGuard,
        };
        use halcyon::core::scene::{SceneBuilder, SceneNode};
        use halcyon::core::text_engine::TextEngine;
        use halcyon::core::theme::Theme;
        use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
        use halcyon::prelude::{Button, Flex};
        use halcyon::widgets::{container::Container, scroll_area::ScrollArea};
        use std::time::{Duration, Instant};

        fn position(tree: &WidgetTree, hint: NodeId, theme: &Theme, text: &mut dyn TextEngine) -> Option<Point> {
            let mut scene = SceneBuilder::with_scale_factor(2.0);
            let icons = IconRegistry::new(&[]);
            let timeline = Timeline::new();
            let interpolated = InterpolatedVisualRects::new();
            let mut regions = Vec::new();
            let mut triggers = Vec::new();
            {
                let _paint = PaintAuthorityGuard::enter();
                let mut cx = PaintContext::new(tree, &mut scene, theme, text, &icons, 0,
                    &timeline, &interpolated, &mut regions, &mut triggers, 2.0, None,
                    KeyboardAuthorityMode::Navigation);
                tree.node(hint).unwrap().widget().paint_overlay(&mut cx,
                    tree.get_absolute_paint_rect(hint).unwrap(), tree.widget_id_for_node(hint).unwrap());
            }
            assert!(regions.is_empty());
            assert!(triggers.is_empty());
            let viewport = tree.get_absolute_paint_rect(tree.root().unwrap()).unwrap();
            scene.build().root.into_iter().find_map(|node| match node {
                SceneNode::Text(text) if text.text == STEPS[0].0 => {
                    for background in &text.backgrounds {
                        let x = text.position.x + background.x_offset;
                        let y = text.position.y + background.y_offset;
                        assert!(x >= viewport.x && y >= viewport.y);
                        assert!(x + background.width <= viewport.right());
                        assert!(y + background.height <= viewport.bottom());
                    }
                    Some(text.position)
                }
                _ => None,
            })
        }

        let theme = super::super::super::app::todo_theme(false);
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let scroll = tree.add_child(root,
            Box::new(ScrollArea::new_unwired().with_viewport_size(560.0, 180.0).with_scrollbars(false)), None, 0);
        let content = tree.add_child(scroll, Box::new(Flex::column().with_spacing(12.0)), None, 0);
        tree.node_mut(scroll).unwrap().widget_mut().as_any_mut()
            .downcast_mut::<ScrollArea>().unwrap().wire_content(content);
        let first = tree.add_child(content, Box::new(Button::with_text("First target")), None, 0);
        tree.add_child(content, Box::new(Container::empty().with_height(48.0)), None, 0);
        let second = tree.add_child(content, Box::new(Button::with_text("Second target")), None, 0);
        tree.add_child(content, Box::new(Container::empty().with_height(300.0)), None, 0);
        let hint = tree.add_child(root, Box::new(TourHint::new(root)), None, 0);
        let start = Instant::now();
        let mut ticker = EngineTicker::new(start);
        let mut frame = 0;
        let mut layout = |tree: &mut WidgetTree, size, text: &mut dyn TextEngine| {
            ticker.begin_frame_at(start + Duration::from_millis(frame * 16));
            frame += 1;
            let _layout = LayoutAuthorityGuard::enter();
            layout_tree(tree, root, Constraints::tight(size), &theme, text, None);
        };
        layout(&mut tree, Size::new(720.0, 300.0), &mut text);
        let mut tour = TodoTour::new();
        tour.start();
        tour.place(&mut tree, hint, root, [first; 6]);
        let initial = position(&tree, hint, &theme, &mut text).unwrap();
        tree.node_mut(hint).unwrap().dirty_paint = false;
        tour.place(&mut tree, hint, root, [second; 6]);
        assert!(tree.node(hint).unwrap().dirty_paint);
        let changed = position(&tree, hint, &theme, &mut text).unwrap();
        assert!(changed.y > initial.y);
        tree.node_mut(hint).unwrap().dirty_paint = false;
        {
            let _update = UpdateAuthorityGuard::enter();
            tree.node_mut(scroll).unwrap().widget_mut().as_any_mut()
                .downcast_mut::<ScrollArea>().unwrap().scroll_to(0.0, 40.0);
        }
        tour.place(&mut tree, hint, root, [second; 6]);
        assert!(tree.node(hint).unwrap().dirty_paint);
        let scrolled = position(&tree, hint, &theme, &mut text).unwrap();
        assert!((changed.y - scrolled.y - 40.0).abs() < 0.01);
        layout(&mut tree, Size::new(480.0, 220.0), &mut text);
        tour.place(&mut tree, hint, root, [second; 6]);
        let resized = position(&tree, hint, &theme, &mut text).unwrap();
        let viewport = tree.get_absolute_paint_rect(root).unwrap();
        assert!(viewport.contains(resized));
        tour.obscured = true;
        tour.place(&mut tree, hint, root, [second; 6]);
        assert!(position(&tree, hint, &theme, &mut text).is_none());
        tour.obscured = false;
        tour.place(&mut tree, hint, root, [second; 6]);
        assert_eq!(position(&tree, hint, &theme, &mut text), Some(resized));
        {
            let _update = UpdateAuthorityGuard::enter();
            tree.node_mut(scroll).unwrap().widget_mut().as_any_mut()
                .downcast_mut::<ScrollArea>().unwrap().scroll_to(0.0, 500.0);
        }
        tour.place(&mut tree, hint, root, [second; 6]);
        assert!(position(&tree, hint, &theme, &mut text).is_none());
        let previous_owner = tree.widget_id_for_node(second).unwrap();
        tree.remove_node(second);
        tour.place(&mut tree, hint, root, [second; 6]);
        assert!(position(&tree, hint, &theme, &mut text).is_none());
        let remounted = tree.add_child(content, Box::new(Button::with_text("Remounted target")), None, 0);
        assert_ne!(tree.widget_id_for_node(remounted).unwrap(), previous_owner);
        layout(&mut tree, Size::new(480.0, 220.0), &mut text);
        {
            let _update = UpdateAuthorityGuard::enter();
            let area = tree.node_mut(scroll).unwrap().widget_mut().as_any_mut()
                .downcast_mut::<ScrollArea>().unwrap();
            area.scroll_to(0.0, area.content_extent_height());
        }
        tour.place(&mut tree, hint, root, [remounted; 6]);
        let restored = position(&tree, hint, &theme, &mut text).unwrap();
        assert!(viewport.contains(restored));
        tree.node_mut(hint).unwrap().dirty_paint = false;
        tour.place(&mut tree, hint, root, [remounted; 6]);
        assert!(!tree.node(hint).unwrap().dirty_paint);
        println!("Tour positions initial {initial:?}, changed {changed:?}, scrolled {scrolled:?}, resized {resized:?}, remounted {restored:?}; obscured, clipped and removed targets emit no hint.");
    }

    #[test]
    fn guided_tour_accepts_only_current_action_or_manual_progress_and_restarts() {
        let mut tour = TodoTour::new();
        assert_eq!(tour.controls(), TourControls::Start);
        assert!(!tour.signal(TourAction::Project));
        tour.start();
        assert!(!tour.signal(TourAction::Completed));
        assert!(tour.signal(TourAction::Project));
        tour.next();
        assert!(tour.signal(TourAction::Created));
        assert!(tour.signal(TourAction::Edited));
        assert!(tour.signal(TourAction::Completed));
        assert!(tour.controls() == TourControls::Finish);
        assert!(tour.signal(TourAction::Context));
        tour.start();
        tour.next();
        tour.end();
        assert!(tour.instruction.is_none());
        tour.start();
        assert!(tour.signal(TourAction::Project));
    }
}
