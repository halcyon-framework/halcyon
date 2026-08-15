//! SPEC-HAL-294 reusable node graph surface widget.
//!
//! This widget renders a disposable `NodeGraphProjection` and applies
//! view-only session interactions to the caller-owned `NodeEditorSession`.
//! `NodeGraphDocument`, catalogs, registry, and graph mutations remain outside
//! the widget per SPEC-HAL-293 and SPEC-HAL-294.

use std::cell::RefCell;
use std::rc::Rc;

use crate::core::event::{CursorIcon, Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{Point, RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT, RoundedCorners};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::canvas::{CanvasTransform, WorldPoint, WorldRect};
use crate::model::node_editor::{NodeEditorSession, SelectionIntent};
use crate::model::node_graph_projection::{
    FrameProjection, FrameVisualState, NodeGraphProjection, NodeProjection, NodeVisualState,
    PortProjection, WireProjection, WireVisualState,
};
use crate::utils::id::WidgetInternalId;

/// SPEC-HAL-294 reusable read-only node graph surface.
pub struct NodeGraphSurface {
    id: WidgetInternalId,
    projection: NodeGraphProjection,
    session: Rc<RefCell<NodeEditorSession>>,
    min_size: Size,
    pan: Option<PanSession>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct PanSession {
    start_local: (f32, f32),
    start_offset: (f64, f64),
}

impl NodeGraphSurface {
    /// SPEC-HAL-294: builds a widget over caller-owned projection/session authority.
    pub fn new(projection: NodeGraphProjection, session: Rc<RefCell<NodeEditorSession>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            projection,
            session,
            min_size: Size::new(640.0, 480.0),
            pan: None,
        }
    }

    /// SPEC-HAL-294: replaces disposable projection data without changing authority.
    pub fn set_projection(&mut self, projection: NodeGraphProjection) {
        self.projection = projection;
    }

    /// SPEC-HAL-294: caller-owned session shared with the surface.
    pub fn session(&self) -> Rc<RefCell<NodeEditorSession>> {
        Rc::clone(&self.session)
    }

    /// SPEC-HAL-294: minimum layout size for the embeddable surface.
    pub fn with_min_size(mut self, min_size: Size) -> Self {
        self.min_size = min_size;
        self
    }

    /// SPEC-HAL-294: current disposable projection.
    pub fn projection(&self) -> &NodeGraphProjection {
        &self.projection
    }

    fn transform(&self) -> CanvasTransform {
        self.session.borrow().viewport.transform
    }

    fn world_from_local(&self, local: (f32, f32)) -> WorldPoint {
        self.transform().screen_to_world(local.0, local.1)
    }

    fn select_at(&mut self, local: (f32, f32), additive: bool) -> bool {
        let world = self.world_from_local(local);
        let Some(hit) = self.projection.canvas().hit_test(world) else {
            self.session
                .borrow_mut()
                .apply_selection_intent(SelectionIntent::Clear, self.projection.canvas());
            return true;
        };

        let intent = if additive {
            SelectionIntent::Toggle(hit.id)
        } else {
            SelectionIntent::Replace(hit.id)
        };
        self.session
            .borrow_mut()
            .apply_selection_intent(intent, self.projection.canvas());
        true
    }

    fn zoom_at(&mut self, local: (f32, f32), delta_y: f32) {
        let mut session = self.session.borrow_mut();
        let fixed_world = session.viewport.transform.screen_to_world(local.0, local.1);
        let zoom_factor = if delta_y > 0.0 { 1.0 / 1.1 } else { 1.1 };
        let zoom = (session.viewport.transform.zoom * zoom_factor).clamp(0.1, 10.0);
        session.viewport.transform.zoom = zoom;
        session.viewport.transform.offset_x = fixed_world.x - local.0 as f64 / zoom;
        session.viewport.transform.offset_y = fixed_world.y - local.1 as f64 / zoom;
    }
}

impl WidgetDowncast for NodeGraphSurface {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for NodeGraphSurface {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(self.min_size))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.push_rounded_rect(
            rect,
            Color::from_hex(0xF6F8FA),
            RoundedCorners::uniform(4.0),
            LAYER_CONTENT,
            cx.scene_key,
        );

        let transform = self.transform();
        paint_grid(cx, rect, &transform);
        for frame in self.projection.frames() {
            paint_frame(cx, rect, &transform, frame);
        }
        for wire in self.projection.wires() {
            paint_wire(cx, rect, &transform, wire);
        }
        for node in self.projection.nodes() {
            paint_node(cx, rect, &transform, node);
        }
        for port in self.projection.ports() {
            paint_port(cx, rect, &transform, port);
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        let Event::Pointer(pointer) = event else {
            return false;
        };

        match pointer.kind {
            PointerEventKind::Scroll { delta_y, .. } => {
                if delta_y == 0.0 {
                    return false;
                }
                self.zoom_at(pointer.local_pos, delta_y);
                cx.invalidate_layout();
                true
            }
            PointerEventKind::Down if pointer.button == Some(PointerButton::Auxiliary) => {
                cx.request_focus();
                cx.capture_pointer(PointerButton::Auxiliary);
                let transform = self.transform();
                self.pan = Some(PanSession {
                    start_local: pointer.local_pos,
                    start_offset: (transform.offset_x, transform.offset_y),
                });
                cx.request_cursor(CursorIcon::Move);
                true
            }
            PointerEventKind::Down if pointer.button == Some(PointerButton::Primary) => {
                cx.request_focus();
                let additive =
                    pointer.modifiers.ctrl || pointer.modifiers.meta || pointer.modifiers.shift;
                let handled = self.select_at(pointer.local_pos, additive);
                if handled {
                    cx.invalidate_layout();
                }
                handled
            }
            PointerEventKind::Move => {
                let Some(pan) = self.pan else {
                    return false;
                };
                let mut session = self.session.borrow_mut();
                let zoom = session.viewport.transform.zoom;
                session.viewport.transform.offset_x =
                    pan.start_offset.0 - (pointer.local_pos.0 - pan.start_local.0) as f64 / zoom;
                session.viewport.transform.offset_y =
                    pan.start_offset.1 - (pointer.local_pos.1 - pan.start_local.1) as f64 / zoom;
                cx.invalidate_layout();
                cx.request_cursor(CursorIcon::Move);
                true
            }
            PointerEventKind::Up if pointer.button == Some(PointerButton::Auxiliary) => {
                if self.pan.take().is_some() {
                    cx.release_pointer();
                    cx.invalidate_layout();
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn wants_scroll(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "NodeGraphSurface"
    }
}

fn paint_grid(cx: &mut PaintContext, rect: RectF, transform: &CanvasTransform) {
    if transform.zoom <= 0.0 {
        return;
    }
    let minor = Color::from_srgb(0.82, 0.85, 0.89, 0.36);
    let major = Color::from_srgb(0.70, 0.74, 0.80, 0.46);
    let world_step = 32.0;
    let spacing = (world_step * transform.zoom) as f32;
    if spacing < 8.0 {
        return;
    }

    let world_left = transform.offset_x;
    let world_right = transform.offset_x + rect.width as f64 / transform.zoom;
    let first_x = (world_left / world_step).floor() as i64 - 1;
    let last_x = (world_right / world_step).ceil() as i64 + 1;
    for grid_x in first_x..=last_x {
        let world_x = grid_x as f64 * world_step;
        let x = (rect.x + ((world_x - transform.offset_x) * transform.zoom) as f32).round();
        if x < rect.x - 1.0 || x > rect.x + rect.width + 1.0 {
            continue;
        }
        let color = if grid_x.rem_euclid(4) == 0 {
            major
        } else {
            minor
        };
        cx.scene.push_rect(
            RectF::new(x, rect.y, 1.0, rect.height),
            color,
            LAYER_CONTENT + 1,
            cx.scene_key,
        );
    }

    let world_top = transform.offset_y;
    let world_bottom = transform.offset_y + rect.height as f64 / transform.zoom;
    let first_y = (world_top / world_step).floor() as i64 - 1;
    let last_y = (world_bottom / world_step).ceil() as i64 + 1;
    for grid_y in first_y..=last_y {
        let world_y = grid_y as f64 * world_step;
        let y = (rect.y + ((world_y - transform.offset_y) * transform.zoom) as f32).round();
        if y < rect.y - 1.0 || y > rect.y + rect.height + 1.0 {
            continue;
        }
        let color = if grid_y.rem_euclid(4) == 0 {
            major
        } else {
            minor
        };
        cx.scene.push_rect(
            RectF::new(rect.x, y, rect.width, 1.0),
            color,
            LAYER_CONTENT + 1,
            cx.scene_key,
        );
    }
}

fn paint_frame(
    cx: &mut PaintContext,
    origin: RectF,
    transform: &CanvasTransform,
    frame: &FrameProjection,
) {
    let rect = world_rect_to_screen(
        origin,
        transform,
        WorldRect::new(
            frame.position.x,
            frame.position.y,
            frame.size.0,
            frame.size.1,
        ),
    );
    let border = match frame.state {
        FrameVisualState::Selected => Color::from_srgb(0.45, 0.62, 0.86, 0.95),
        FrameVisualState::Resizing => Color::from_srgb(0.76, 0.64, 0.20, 0.95),
        FrameVisualState::Hovered => Color::from_srgb(0.56, 0.63, 0.72, 0.78),
        FrameVisualState::Default => frame.color.with_alpha(0.62),
    };
    cx.scene.push_rounded_rect(
        rect,
        frame.color.with_alpha(0.10),
        RoundedCorners::uniform(6.0),
        LAYER_CONTENT + 2,
        cx.scene_key,
    );
    cx.scene
        .push_border_rect(rect, border, 1.25, LAYER_CONTENT + 3, cx.scene_key);
    paint_text(
        cx,
        &frame.title,
        rect.x + 12.0,
        rect.y + 10.0,
        12.0,
        Color::from_hex(0x57606A),
    );
}

fn paint_wire(
    cx: &mut PaintContext,
    origin: RectF,
    transform: &CanvasTransform,
    wire: &WireProjection,
) {
    let from = world_point_to_screen(origin, transform, wire.from_pos);
    let to = world_point_to_screen(origin, transform, wire.to_pos);
    let mid_x = (from.x + to.x) * 0.5;
    let color = match wire.state {
        WireVisualState::Selected => Color::from_srgb(0.26, 0.44, 0.78, 1.0),
        WireVisualState::Critical => Color::from_srgb(0.84, 0.48, 0.12, 1.0),
        WireVisualState::Preview => Color::from_srgb(0.38, 0.52, 0.72, 0.68),
        WireVisualState::Hovered => Color::from_srgb(0.38, 0.52, 0.72, 0.90),
        WireVisualState::Dimmed => Color::from_srgb(0.48, 0.52, 0.58, 0.50),
        WireVisualState::Default => wire.color.unwrap_or_else(|| Color::from_hex(0x57606A)),
    };
    cx.scene.push_polyline(
        vec![from, Point::new(mid_x, from.y), Point::new(mid_x, to.y), to],
        2.0,
        color,
        LAYER_CONTENT + 6,
        cx.scene_key,
    );
}

fn paint_node(
    cx: &mut PaintContext,
    origin: RectF,
    transform: &CanvasTransform,
    node: &NodeProjection,
) {
    let rect = world_rect_to_screen(origin, transform, node.bounds());
    let title_rect = RectF::new(rect.x, rect.y, rect.width, 28.0 * transform.zoom as f32);
    let selected = matches!(
        node.state,
        NodeVisualState::Selected | NodeVisualState::Running
    );
    let border = match node.state {
        NodeVisualState::Selected => Color::from_srgb(0.36, 0.52, 0.78, 1.0),
        NodeVisualState::Running => Color::from_srgb(0.76, 0.52, 0.12, 1.0),
        NodeVisualState::Completed => Color::from_srgb(0.26, 0.62, 0.40, 1.0),
        NodeVisualState::Error => Color::from_srgb(0.84, 0.20, 0.20, 1.0),
        NodeVisualState::Hovered => Color::from_srgb(0.42, 0.48, 0.56, 0.95),
        NodeVisualState::Default => Color::from_hex(0x8C959F),
    };

    cx.scene.push_rounded_rect(
        rect,
        Color::from_hex(0xFFFFFF),
        RoundedCorners::uniform(6.0),
        LAYER_CONTENT + 8,
        cx.scene_key,
    );
    cx.scene.push_rect(
        title_rect,
        node.color.with_alpha(if selected { 0.95 } else { 0.82 }),
        LAYER_CONTENT + 9,
        cx.scene_key,
    );
    cx.scene.push_border_rect(
        rect,
        border,
        if selected { 2.0 } else { 1.0 },
        LAYER_CONTENT + 10,
        cx.scene_key,
    );
    paint_text(
        cx,
        &node.title,
        rect.x + 12.0,
        rect.y + 8.0,
        12.0,
        Color::from_hex(0x24292F),
    );
}

fn paint_port(
    cx: &mut PaintContext,
    origin: RectF,
    transform: &CanvasTransform,
    port: &PortProjection,
) {
    let center = world_point_to_screen(origin, transform, port.world_pos);
    let radius = 6.0_f32.max((5.0 * transform.zoom as f32).min(9.0));
    let outline = if port.connection_count > 0 {
        Color::from_hex(0xFFFFFF)
    } else {
        Color::from_srgb(0.40, 0.46, 0.55, 1.0)
    };
    cx.scene.push_circle(
        center,
        radius + 2.0,
        outline,
        LAYER_CONTENT + 12,
        cx.scene_key,
    );
    cx.scene
        .push_circle(center, radius, port.color, LAYER_CONTENT + 13, cx.scene_key);
}

fn world_point_to_screen(origin: RectF, transform: &CanvasTransform, point: WorldPoint) -> Point {
    let (x, y) = transform.world_to_screen(point);
    Point::new(origin.x + x, origin.y + y)
}

fn world_rect_to_screen(origin: RectF, transform: &CanvasTransform, rect: WorldRect) -> RectF {
    let top_left = world_point_to_screen(origin, transform, WorldPoint::new(rect.x, rect.y));
    RectF::new(
        top_left.x,
        top_left.y,
        (rect.width * transform.zoom) as f32,
        (rect.height * transform.zoom) as f32,
    )
}

fn paint_text(cx: &mut PaintContext, text: &str, x: f32, y: f32, size: f32, color: Color) {
    let run = cx.text_engine.shape(text, size);
    cx.text_engine.draw(&run, x, y, color, cx.scene);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::canvas::CanvasEntityId;
    use crate::model::node_graph::{
        GraphDelta, GraphTransaction, GraphTransactionContext, NodeGraphDocument, NodeType,
        NodeTypeCatalog, PortCardinality, PortDefinition, PortDirection, PortTypeId, PortTypeInfo,
        PortTypeRegistry,
    };

    fn graph_context<'a>(
        catalog: &'a NodeTypeCatalog,
        registry: &'a PortTypeRegistry,
    ) -> GraphTransactionContext<'a> {
        GraphTransactionContext {
            catalog,
            port_registry: registry,
            validator: None,
        }
    }

    fn sample_projection() -> NodeGraphProjection {
        let signal = PortTypeId(1);
        let mut registry = PortTypeRegistry::new();
        registry.register(PortTypeInfo {
            type_id: signal,
            name: "Signal".to_string(),
            color: Color::from_hex(0x4F8FEA),
            compatible_with: vec![signal],
        });

        let mut catalog = NodeTypeCatalog::new();
        catalog.register(NodeType {
            type_id: 10,
            name: "Source".to_string(),
            category: "Test".to_string(),
            default_title: "Source".to_string(),
            default_color: Color::from_hex(0x4F8FEA),
            input_ports: vec![],
            output_ports: vec![PortDefinition {
                port_id: 0,
                label: "out".to_string(),
                direction: PortDirection::Output,
                type_id: signal,
                max_connections: PortCardinality::Multiple,
            }],
            resizable: false,
            collapsible: true,
        });

        let mut document = NodeGraphDocument::new(1, "test");
        let commit = document
            .apply(
                GraphTransaction::AddNode {
                    type_id: 10,
                    position: (10.0, 20.0),
                    title: Some("Source".to_string()),
                },
                graph_context(&catalog, &registry),
            )
            .unwrap();
        assert!(matches!(commit.delta, GraphDelta::AddNode { .. }));
        NodeGraphProjection::from_document(&document, &catalog, &registry).unwrap()
    }

    #[test]
    fn node_graph_surface_selection_mutates_external_session_only() {
        let projection = sample_projection();
        let session = Rc::new(RefCell::new(NodeEditorSession::new()));
        let before_projection_revision = projection.revision();
        let mut surface = NodeGraphSurface::new(projection, Rc::clone(&session));

        assert!(surface.select_at((20.0, 30.0), false));

        let selection = &session.borrow().selection;
        assert_eq!(selection.entities, vec![CanvasEntityId::Node(1)]);
        assert_eq!(surface.projection().revision(), before_projection_revision);
    }

    #[test]
    fn node_graph_surface_empty_click_clears_external_session_selection() {
        let projection = sample_projection();
        let session = Rc::new(RefCell::new(NodeEditorSession::new()));
        session
            .borrow_mut()
            .selection
            .replace(CanvasEntityId::Node(1));
        let mut surface = NodeGraphSurface::new(projection, Rc::clone(&session));

        assert!(surface.select_at((400.0, 400.0), false));

        assert!(session.borrow().selection.entities.is_empty());
    }
}
