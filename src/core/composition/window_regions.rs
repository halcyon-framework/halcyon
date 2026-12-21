//! Explicit ordinary retained region declarations for the App-owned native
//! geometry investigation. No region owns native geometry or capture.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowRegionOperation {
    Move,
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

/// A retained region around an ordinary presentation recipe. The region is
/// eligible only on its own hit, never by ancestry of an interactive child.
pub struct WindowRegionRecipe<R: Mount> {
    operation:  WindowRegionOperation,
    content:    R,
    params:     Option<FlexParams>,
    background: Option<(Color, Color)>,
}

pub fn window_move_region<R: Mount>(content: R) -> WindowRegionRecipe<R> {
    WindowRegionRecipe {
        operation: WindowRegionOperation::Move,
        content,
        params: None,
        background: None,
    }
}

pub fn window_resize_region<R: Mount>(direction: WindowResizeDirection, content: R) -> WindowRegionRecipe<R> {
    WindowRegionRecipe {
        operation: WindowRegionOperation::Resize(direction),
        content,
        params: None,
        background: None,
    }
}

impl<R: Mount> WindowRegionRecipe<R> {
    pub fn with_flex(mut self, params: FlexParams) -> Self {
        self.params = Some(params);

        self
    }

    /// Optional authored active/inactive backgrounds. The existing per-window
    /// appearance publication supplies their selector; child focus plays no role.
    pub fn with_background(mut self, active: Color, inactive: Color) -> Self {
        self.background = Some((active, inactive));

        self
    }
}

impl<R: Mount> Mount for WindowRegionRecipe<R> {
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

pub struct WindowRegion {
    id:         WidgetInternalId,
    operation:  WindowRegionOperation,
    background: Option<(Color, Color)>,
}

impl WindowRegion {
    pub fn operation(&self) -> WindowRegionOperation {
        self.operation
    }
}

impl WidgetDowncast for WindowRegion {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for WindowRegion {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let [content] = children else {
            panic!("window region requires one installed ordinary content root")
        };
        let measured = cx.layout_child(*content, constraints);
        let size = constraints.constrain(Size::new(measured.width, measured.height));

        cx.set_child_rect(*content, RectF::new(0.0, 0.0, size.width, size.height));

        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if let Some((active, inactive)) = self.background {
            let active_window = cx
                .appearance_facts()
                .is_some_and(|facts| facts.window_active() && facts.interaction_domain_active());
            cx.scene.push_rect(rect, if active_window { active } else { inactive }, 0, None);
        }
    }

    fn gesture_surface(&self) -> &'static [GestureKind] {
        match self.operation {
            WindowRegionOperation::Move => &[GestureKind::Drag],
            WindowRegionOperation::Resize(_) => &[GestureKind::Resize],
        }
    }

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

    fn debug_type_name(&self) -> &'static str {
        "WindowRegion"
    }
}
