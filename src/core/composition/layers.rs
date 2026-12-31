//! Closed ordinary layering under HAL-408 §33; no overlay or lifetime policy.

use super::*;
use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, WidgetDowncast},
        widget_tree::OverflowMode,
    },
    utils::id::WidgetInternalId,
};

struct Underlay {
    id:       WidgetInternalId,
    size:     Size,
    viewport: bool,
}

impl WidgetDowncast for Underlay {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Underlay {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn needs_viewport_constraint(&self) -> bool {
        self.viewport
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let [background, content] = children else {
            panic!("HAL-408: underlay requires its closed pair")
        };

        let result = cx.layout_child_full(*content, constraints);
        self.size = result.size;
        let rect = RectF::new(0.0, 0.0, result.size.width, result.size.height);
        cx.set_child_rect(*content, rect);

        // Background measurement does not contribute to the returned content result.
        cx.layout_child(*background, Constraints::tight(result.size));
        cx.set_child_rect(*background, rect);

        result
    }

    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}

    fn clip_bounds(&self) -> Option<RectF> {
        Some(RectF::new(0.0, 0.0, self.size.width, self.size.height))
    }
}

/// Two separately authored roots, ordered background then content at Main 16.
/// Only their exact outputs are exposed; the private host cannot be replaced.
pub struct UnderlayRecipe<B: Mount, C: Mount> {
    background: B,
    content:    C,
    params:     Option<FlexParams>,
}

/// Compose ordinary background and foreground content at the foreground's actual
/// size. The real incoming constraints reach the foreground unchanged.
pub fn underlay<B: Mount, C: Mount>(background: B, content: C) -> UnderlayRecipe<B, C> {
    UnderlayRecipe {
        background,
        content,
        params: None,
    }
}

impl<B: Mount, C: Mount> UnderlayRecipe<B, C> {
    /// Apply ordinary Flex placement to the outer root only.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }
}

impl<B: Mount, C: Mount> Mount for UnderlayRecipe<B, C> {
    type Output = (B::Output, C::Output);
}

impl<B: Mount, C: Mount> private::Sealed for UnderlayRecipe<B, C> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let host = private::insert(
            &mut cx,
            Underlay {
                id:       WidgetInternalId::new(),
                size:     Size::zero(),
                viewport: false,
            },
            self.params,
            0,
        );

        let background = match self.background.install(private::Install::ordinary(cx.tree, host)) {
            Ok(value) => value,
            Err(error) => {
                cx.tree.remove_node(host);
                return Err(error);
            }
        };

        let content = match self.content.install(private::Install::ordinary(cx.tree, host)) {
            Ok(value) => value,
            Err(error) => {
                cx.tree.remove_node(host);
                return Err(error);
            }
        };

        // The content alone supplies this host's viewport requirement.
        let viewport = cx
            .tree
            .node(content.node)
            .expect("installed underlay content")
            .widget()
            .needs_viewport_constraint();
        cx.tree
            .node_mut(host)
            .expect("installed underlay host")
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Underlay>()
            .expect("private underlay type")
            .viewport = viewport;

        // The complete Main 16 group preserves background before content.
        if let Err(error) = cx
            .tree
            .set_control_subtree_order(host, &[background.node, content.node], ControlSubtreePlacement::Main { z_index: 16 })
        {
            cx.tree.remove_node(host);
            return Err(MountError::Order(error));
        }

        Ok(private::Installed {
            node:   host,
            output: (background.output, content.output),
        })
    }
}

/// An ordinary in-flow use of the shared private frame and its real optional action.
pub struct InlineFrameRecipe<R: Mount> {
    title:  String,
    body:   R,
    icon:   Option<IconId>,
    action: Option<Button>,
    params: Option<FlexParams>,
}

/// Mount the shared frame without modality, scrim, focus or dismissal policy.
/// The returned output is exactly the body's existing output.
pub fn inline_frame<R: Mount>(title: impl Into<String>, body: R) -> InlineFrameRecipe<R> {
    InlineFrameRecipe {
        title: title.into(),
        body,
        icon: None,
        action: None,
        params: None,
    }
}

impl<R: Mount> InlineFrameRecipe<R> {
    /// Supply an ordinary registered heading icon.
    pub fn with_header_icon(mut self, icon: IconId) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Supply the actual trailing Button, with its caller-owned command and policy.
    pub fn with_action(mut self, action: Button) -> Self {
        self.action = Some(action);
        self
    }

    /// Apply ordinary Flex placement to the outer frame only.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }
}

impl<R: Mount> Mount for InlineFrameRecipe<R> {
    type Output = R::Output;
}

impl<R: Mount> private::Sealed for InlineFrameRecipe<R> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let host = private::insert(&mut cx, ModalFrame::inline(self.title, self.icon, self.action.is_some()), self.params, 0);

        let body = match self.body.install(private::Install::ordinary(cx.tree, host)) {
            Ok(value) => value,
            Err(error) => {
                cx.tree.remove_node(host);
                return Err(error);
            }
        };
        cx.tree.set_overflow(body.node, OverflowMode::Clip);
        let mut members = vec![body.node];

        // The optional action must finish installation before the complete Main 16 order is qualified.
        if let Some(action) = self.action {
            match widget(action).install(private::Install::ordinary(cx.tree, host)) {
                Ok(action) => {
                    cx.tree.set_overflow(action.node, OverflowMode::Clip);
                    members.push(action.node);
                }
                Err(error) => {
                    cx.tree.remove_node(host);
                    return Err(error);
                }
            }
        }

        if let Err(error) = cx.tree.set_control_subtree_order(host, &members, ControlSubtreePlacement::Main { z_index: 16 }) {
            cx.tree.remove_node(host);
            return Err(MountError::Order(error));
        }

        Ok(private::Installed {
            node:   host,
            output: body.output,
        })
    }
}
