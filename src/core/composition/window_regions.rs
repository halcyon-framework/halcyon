//! HAL408 retained region declarations for the bounded HAL424 geometry investigation.
//!
//! These ordinary widgets measure/paint content and offer existing gestures. The
//! App and interaction domain retain native admission, progression and capture;
//! a region declaration is not production or platform qualification.
use super::{Mount, MountError, private};
use crate::{
    core::{
        app::WindowResizeDirection,
        event::{CursorIcon, Event, EventPhase, GestureKind, PointerButton, PointerEventKind},
        layout::{Constraints, FlexParams, LayoutResult},
        math::{RectF, Size},
        paint::Color,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetHandle},
    },
    utils::id::WidgetInternalId,
};

/// An offered geometry gesture for an explicit retained region, not an issued native operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowRegionOperation {
    /// Offers an ordinary Drag gesture for movement.
    Move,

    /// Offers an ordinary Resize gesture for the supplied edge or corner.
    Resize(WindowResizeDirection),
}

impl WindowRegionOperation {
    pub(crate) fn gesture(self) -> GestureKind {
        match self {
            Self::Move => GestureKind::Drag,
            Self::Resize(_) => GestureKind::Resize,
        }
    }

    pub(crate) fn cursor(self) -> CursorIcon {
        use WindowResizeDirection::*;

        match self {
            Self::Move => CursorIcon::Move,
            Self::Resize(Left | Right) => CursorIcon::EwResize,
            Self::Resize(Top | Bottom) => CursorIcon::NsResize,
            Self::Resize(TopLeft | BottomRight) => CursorIcon::NwseResize,
            Self::Resize(TopRight | BottomLeft) => CursorIcon::NeswResize,
        }
    }
}

/// A consumed HAL408 recipe wrapping ordinary presentation in an explicit HAL424 region.
/// The region is eligible on its own hit, not merely by ancestry of an interactive child.
/// The content must install one direct root; App/domain owners retain geometry and capture.
pub struct WindowRegionRecipe<R: Mount> {
    operation:  WindowRegionOperation,
    content:    R,
    params:     Option<FlexParams>,
    background: Option<(Color, Color)>,
}

/// Stores a movement-region declaration around `content`, with no background or parent-placement override.
/// Construction mounts nothing and starts no native operation.
pub fn window_move_region<R: Mount>(content: R) -> WindowRegionRecipe<R> {
    WindowRegionRecipe {
        operation: WindowRegionOperation::Move,
        content,
        params: None,
        background: None,
    }
}

/// Stores a directional resize-region declaration around `content`, with no background or placement override.
/// The supplied direction is an offer; construction grants no gesture or native geometry authority.
pub fn window_resize_region<R: Mount>(direction: WindowResizeDirection, content: R) -> WindowRegionRecipe<R> {
    WindowRegionRecipe {
        operation: WindowRegionOperation::Resize(direction),
        content,
        params: None,
        background: None,
    }
}

impl<R: Mount> WindowRegionRecipe<R> {
    /// Replaces parent-placement parameters for the region root, leaving the content recipe unchanged.
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);
        self
    }

    /// Stores optional active/inactive backgrounds for the region's ordinary paint.
    /// Selection requires both active-window and active-interaction-domain appearance facts;
    /// child focus does not select the active color. This changes no geometry or input policy.
    pub fn with_background(mut self, active: Color, inactive: Color) -> Self {
        self.background = Some((active, inactive));
        self
    }
}

impl<R: Mount> Mount for WindowRegionRecipe<R> {
    /// The installed region's checked handle paired with the content recipe's unchanged `R::Output`.
    type Output = (WidgetHandle<WindowRegion>, R::Output);
}

impl<R: Mount> private::Sealed for WindowRegionRecipe<R> {
    fn install(self, mut cx: private::Install<'_>) -> Result<private::Installed<<Self as Mount>::Output>, MountError> {
        let host = private::insert(
            &mut cx,
            WindowRegion {
                id:         WidgetInternalId::new(),
                operation:  self.operation,
                background: self.background,
            },
            self.params,
            0,
        );

        match self.content.install(private::Install::ordinary(cx.tree, host)) {
            Ok(content) => private::capture::<WindowRegion, _>(
                &mut cx,
                private::Installed {
                    node:   host,
                    output: content.output,
                },
            ),
            Err(error) => {
                cx.tree.remove_node(host);

                Err(error)
            }
        }
    }
}

/// An ordinary retained presentation host declaring a move or resize gesture.
/// The bounded HAL424 App integration owns native admission/progression; this widget
/// owns neither capture nor native geometry and does not turn child controls into regions.
pub struct WindowRegion {
    id:         WidgetInternalId,
    operation:  WindowRegionOperation,
    background: Option<(Color, Color)>,
}

impl WindowRegion {
    /// Copies the stored declaration without starting or qualifying a native operation.
    pub fn operation(&self) -> WindowRegionOperation {
        self.operation
    }
}

impl WidgetDowncast for WindowRegion {
    /// Borrows this region as `Any` for the existing concrete downcast path.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Mutably borrows this region as `Any` for the existing concrete downcast path.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for WindowRegion {
    /// Returns the region's stable retained widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Lays out the sole content root with the supplied constraints, constrains its returned
    /// extent and places it at local origin with that size. The region returns `fit` geometry;
    /// no native extent or independent DPI calculation is consulted.
    ///
    /// # Panics
    ///
    /// Requires exactly one installed ordinary content child.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let [content] = children else {
            panic!("window region requires one installed ordinary content root")
        };

        let measured = cx.layout_child(*content, constraints);
        let size = constraints.constrain(Size::new(measured.width, measured.height));

        cx.set_child_rect(*content, RectF::new(0.0, 0.0, size.width, size.height));

        LayoutResult::fit(size)
    }

    /// Paints the optional background at the existing local layer.
    /// Both window and interaction domain must be active to choose the active color;
    /// missing appearance facts select inactive. Ordinary traversal paints the children.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if let Some((active, inactive)) = self.background {
            let active_window = cx
                .appearance_facts()
                .is_some_and(|facts| facts.window_active() && facts.interaction_domain_active());
            cx.scene.push_rect(rect, if active_window { active } else { inactive }, 0, None);
        }
    }

    /// Offers Drag for movement or Resize for resizing to the existing gesture owner.
    /// The declaration itself acquires no capture or native-operation authority.
    fn gesture_surface(&self) -> &'static [GestureKind] {
        match self.operation {
            WindowRegionOperation::Move => &[GestureKind::Drag],
            WindowRegionOperation::Resize(_) => &[GestureKind::Resize],
        }
    }

    /// On Target-phase pointer Move/DragStart, requests the declared cursor. A primary
    /// DragStart requests existing gesture commitment. Always returns `false`, leaving the
    /// event unconsumed; capture and native-operation admission remain external.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase == EventPhase::Target
            && let Event::Pointer(pointer) = event
        {
            if matches!(pointer.kind, PointerEventKind::Move | PointerEventKind::DragStart) {
                cx.request_cursor(self.operation.cursor());
            }

            if pointer.kind == PointerEventKind::DragStart && pointer.button == Some(PointerButton::Primary) {
                cx.request_gesture_commit();
            }
        }

        false
    }

    /// Returns the fixed `WindowRegion` diagnostic type name.
    fn debug_type_name(&self) -> &'static str {
        "WindowRegion"
    }
}
