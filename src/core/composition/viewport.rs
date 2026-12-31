//! Explicit content extent inside an ordinary viewport, HAL-408 §34.

use super::*;
use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, WidgetDowncast},
    },
    utils::id::WidgetInternalId,
};

/// A minimum extent was negative or nonfinite. Construction has no tree effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewportContentError;

impl fmt::Display for ViewportContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("viewport content minimum must be finite and nonnegative")
    }
}

impl std::error::Error for ViewportContentError {}

/// A checked single-body recipe. Only the body's exact output is exposed.
pub struct ViewportContentRecipe<R: Mount> {
    minimum: Size,
    body:    R,
    params:  Option<FlexParams>,
}

/// Fill an enclosing ScrollArea's actual viewport, with an explicit logical
/// minimum working extent. The ScrollArea retains all clipping and scrolling.
pub fn viewport_content<R: Mount>(minimum: Size, body: R) -> Result<ViewportContentRecipe<R>, ViewportContentError> {
    if !minimum.width.is_finite() || !minimum.height.is_finite() || minimum.width < 0.0 || minimum.height < 0.0 {
        return Err(ViewportContentError);
    }
    Ok(ViewportContentRecipe { minimum, body, params: None })
}

impl<R: Mount> ViewportContentRecipe<R> {
    /// Apply Flex placement only to the private outer participant.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }
}

struct ViewportContent {
    id:      WidgetInternalId,
    minimum: Size,
}

impl WidgetDowncast for ViewportContent {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ViewportContent {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn needs_viewport_constraint(&self) -> bool {
        true
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let [body] = children else {
            panic!("HAL-408: viewport content requires its single body")
        };

        let assigned = |minimum: f32, maximum: f32| {
            if maximum.is_finite() {
                maximum.max(0.0)
            } else if minimum.is_finite() {
                minimum.max(0.0)
            } else {
                0.0
            }
        };
        let size = Size::new(assigned(constraints.min_width, constraints.max_width), assigned(constraints.min_height, constraints.max_height));

        let extent = if size.width > 0.0 && size.height > 0.0 {
            Size::new(size.width.max(self.minimum.width), size.height.max(self.minimum.height))
        } else {
            size
        };

        let child = cx.layout_child_full(*body, Constraints::tight(extent));
        cx.set_child_rect(*body, RectF::new(0.0, 0.0, extent.width, extent.height));

        // A nested scrollport contributes its allocated viewport, not its full scrollable content.
        // Ordinary children may extend the reported content beyond that allocation.
        let content = if child.scroll_offset.is_some() {
            extent
        } else {
            Size::new(extent.width.max(child.content_size.width), extent.height.max(child.content_size.height))
        };

        LayoutResult::new(size, content)
    }

    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
}

impl<R: Mount> Mount for ViewportContentRecipe<R> {
    type Output = R::Output;
}

impl<R: Mount> private::Sealed for ViewportContentRecipe<R> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let host = private::insert(
            &mut cx,
            ViewportContent {
                id:      WidgetInternalId::new(),
                minimum: self.minimum,
            },
            self.params,
            0,
        );

        match self.body.install(private::Install::ordinary(cx.tree, host)) {
            Ok(body) => Ok(private::Installed {
                node:   host,
                output: body.output,
            }),
            Err(error) => {
                cx.tree.remove_node(host);
                Err(error)
            }
        }
    }
}
