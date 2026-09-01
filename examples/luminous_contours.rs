//! SPEC-HAL-358 native luminous-contour visual and cadence proof.
//!
//! Run:
//! `cargo run --release --features render-audit --example luminous_contours`

use std::f32::consts::TAU;
use std::sync::Arc;

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{Event, EventPhase, FusedInputEvent};
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{Point, RectF, Size};
use halcyon::core::paint::{
    Color, LuminousContourAppearance, LuminousContourFront, LuminousContourFronts,
};
use halcyon::core::widget::{
    EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast,
};
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::Label;
use halcyon::utils::id::WidgetInternalId;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let app = App::new(AppConfig::new("Luminous Contours").with_size(1180.0, 760.0));
    app.run(LuminousContoursScreen::new());
}

#[derive(Clone)]
struct ContourGeometry {
    points: Arc<[Point]>,
    length: f32,
}

impl ContourGeometry {
    fn from_points(points: Vec<Point>) -> Self {
        let length = points
            .windows(2)
            .map(|segment| segment[0].distance(segment[1]))
            .sum();
        Self {
            points: Arc::from(points),
            length,
        }
    }

    fn empty() -> Self {
        Self {
            points: Arc::from([Point::new(0.0, 0.0), Point::new(1.0, 0.0)]),
            length: 1.0,
        }
    }
}

struct LuminousContoursDemo {
    id: WidgetInternalId,
    size: Size,
    phase: f32,
    ordinary: [ContourGeometry; 4],
    luminous: [ContourGeometry; 4],
    #[cfg(feature = "render-audit")]
    audit_elapsed: f32,
    #[cfg(feature = "render-audit")]
    audit_updates: u64,
    #[cfg(feature = "render-audit")]
    audit_previous: Option<(halcyon::renderer::RenderCadenceSnapshot, u64)>,
}

impl LuminousContoursDemo {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            size: Size::zero(),
            phase: 0.0,
            ordinary: std::array::from_fn(|_| ContourGeometry::empty()),
            luminous: std::array::from_fn(|_| ContourGeometry::empty()),
            #[cfg(feature = "render-audit")]
            audit_elapsed: 0.0,
            #[cfg(feature = "render-audit")]
            audit_updates: 0,
            #[cfg(feature = "render-audit")]
            audit_previous: None,
        }
    }

    fn rebuild_geometry(&mut self, size: Size) {
        if self.size == size {
            return;
        }
        self.size = size;
        let width = size.width.max(320.0);
        let height = size.height.max(320.0);
        let column_width = width * 0.34;
        let left_x = width * 0.09;
        let right_x = width * 0.57;
        let rows = [height * 0.18, height * 0.39, height * 0.62, height * 0.83];

        self.ordinary = build_column(left_x, column_width, rows);
        self.luminous = build_column(right_x, column_width, rows);
    }

    fn front(distance: f32, half_extent: f32, intensity: f32) -> LuminousContourFront {
        LuminousContourFront::try_new(distance, half_extent, intensity)
            .expect("example front stays inside SPEC-HAL-358 bounds")
    }

    fn fronts<const N: usize>(fronts: [LuminousContourFront; N]) -> LuminousContourFronts {
        LuminousContourFronts::try_from_slice(&fronts)
            .expect("example front count stays inside SPEC-HAL-358 bounds")
    }

    #[cfg(feature = "render-audit")]
    fn record_cadence(&mut self, dt: f32) {
        self.audit_elapsed += dt.max(0.0);
        self.audit_updates += 1;
        if self.audit_elapsed < 2.0 {
            return;
        }
        let elapsed = f64::from(self.audit_elapsed);
        let current = halcyon::renderer::render_cadence_snapshot();
        if let Some((previous, previous_updates)) = self.audit_previous {
            let rate = |now: u64, before: u64| now.saturating_sub(before) as f64 / elapsed;
            tracing::info!(
                updates_per_second = rate(self.audit_updates, previous_updates),
                submissions_per_second =
                    rate(current.surface_submissions, previous.surface_submissions),
                presentations_per_second = rate(
                    current.surface_presentations,
                    previous.surface_presentations
                ),
                renderer_advances_per_second = rate(
                    current.renderer_frame_advances,
                    previous.renderer_frame_advances
                ),
                "SPEC-HAL-358 cadence"
            );
        }
        self.audit_previous = Some((current, self.audit_updates));
        self.audit_elapsed = 0.0;
    }
}

impl WidgetDowncast for LuminousContoursDemo {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for LuminousContoursDemo {
    fn update(&mut self, dt: f32, cx: &mut UpdateContext) {
        if dt.is_finite() && dt > 0.0 {
            self.phase = (self.phase + dt.min(0.05) * 0.12).fract();
            #[cfg(feature = "render-audit")]
            self.record_cadence(dt);
            cx.invalidate_paint();
        }
    }

    fn needs_update(&self) -> bool {
        true
    }

    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        self.rebuild_geometry(size);
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.push_rect(rect, Color::from_hex(0x020407), 0, None);

        let ordinary_colors = [
            Color::from_srgb(0.18, 0.70, 0.78, 0.78),
            Color::from_srgb(0.12, 0.54, 0.62, 0.70),
            Color::from_srgb(0.78, 0.50, 0.14, 0.76),
            Color::from_srgb(0.12, 0.60, 0.70, 0.72),
        ];
        for (index, geometry) in self.ordinary.iter().enumerate() {
            cx.scene.push_polyline(
                geometry.points.to_vec(),
                if index == 0 { 1.25 } else { 1.0 },
                ordinary_colors[index],
                1,
                None,
            );
        }

        let low = LuminousContourAppearance::try_new(7.0, 0.24, 2.4)
            .expect("constant luminous appearance");
        let medium = LuminousContourAppearance::try_new(12.0, 0.43, 2.0)
            .expect("constant luminous appearance");
        let colors = [
            Color::from_srgb(0.16, 0.84, 0.92, 0.95),
            Color::from_srgb(0.08, 0.72, 0.78, 0.94),
            Color::from_srgb(1.0, 0.58, 0.13, 0.96),
            Color::from_srgb(0.12, 0.80, 0.90, 0.96),
        ];
        let moving = |geometry: &ContourGeometry, offset: f32| {
            (self.phase + offset).fract() * geometry.length
        };
        let front_sets = [
            LuminousContourFronts::empty(),
            Self::fronts([Self::front(moving(&self.luminous[1], 0.0), 14.0, 0.82)]),
            Self::fronts([
                Self::front(moving(&self.luminous[2], 0.0), 12.0, 0.88),
                Self::front(moving(&self.luminous[2], 0.5), 9.0, 0.58),
            ]),
            Self::fronts([
                Self::front(moving(&self.luminous[3], 0.0), 16.0, 0.92),
                Self::front(moving(&self.luminous[3], 0.33), 10.0, 0.64),
                Self::front(moving(&self.luminous[3], 0.67), 8.0, 0.48),
            ]),
        ];

        for (index, geometry) in self.luminous.iter().enumerate() {
            cx.scene
                .push_luminous_contour(
                    geometry.points.clone(),
                    if index == 0 { 1.5 } else { 1.25 },
                    colors[index],
                    if index < 2 { low } else { medium },
                    front_sets[index],
                    2,
                    None,
                )
                .expect("example geometry remains admitted after resize");
        }

        let divider = RectF::new(
            rect.x + rect.width * 0.5,
            rect.y + 42.0,
            1.0,
            rect.height - 84.0,
        );
        cx.scene
            .push_rect(divider, Color::from_srgb(0.15, 0.23, 0.28, 0.55), 3, None);
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "LuminousContoursDemo"
    }
}

fn build_column(x: f32, width: f32, rows: [f32; 4]) -> [ContourGeometry; 4] {
    let line =
        ContourGeometry::from_points(vec![Point::new(x, rows[0]), Point::new(x + width, rows[0])]);

    let curve = ContourGeometry::from_points(
        (0..=64)
            .map(|index| {
                let t = index as f32 / 64.0;
                Point::new(x + width * t, rows[1] + (t * TAU * 1.5).sin() * 28.0)
            })
            .collect(),
    );

    let square_half = width.min(150.0) * 0.34;
    let square_center = Point::new(x + width * 0.5, rows[2]);
    let square = ContourGeometry::from_points(vec![
        Point::new(
            square_center.x - square_half,
            square_center.y - square_half * 0.62,
        ),
        Point::new(
            square_center.x + square_half,
            square_center.y - square_half * 0.62,
        ),
        Point::new(
            square_center.x + square_half,
            square_center.y + square_half * 0.62,
        ),
        Point::new(
            square_center.x - square_half,
            square_center.y + square_half * 0.62,
        ),
        Point::new(
            square_center.x - square_half,
            square_center.y - square_half * 0.62,
        ),
    ]);

    let radius = width.min(170.0) * 0.30;
    let center = Point::new(x + width * 0.5, rows[3]);
    let circle = ContourGeometry::from_points(
        (0..=96)
            .map(|index| {
                let angle = index as f32 / 96.0 * TAU;
                Point::new(
                    center.x + angle.cos() * radius,
                    center.y + angle.sin() * radius,
                )
            })
            .collect(),
    );

    [line, curve, square, circle]
}

struct LuminousContoursScreen {
    needs_rebuild: bool,
    built: bool,
    placeholder: Label,
}

impl LuminousContoursScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            built: false,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for LuminousContoursScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;
        cx.mount_child(Box::new(LuminousContoursDemo::new()));
        &mut self.placeholder
    }

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retained_screen_build_flag_is_consumed_once() {
        let mut screen = LuminousContoursScreen::new();
        assert!(screen.take_rebuild_flag());
        assert!(!screen.take_rebuild_flag());
        screen.mark_rebuild();
        assert!(screen.take_rebuild_flag());
    }

    #[test]
    fn contour_geometry_reuses_allocations_until_logical_size_changes() {
        let mut demo = LuminousContoursDemo::new();
        demo.rebuild_geometry(Size::new(800.0, 600.0));
        let initial = demo.luminous[0].points.clone();

        demo.rebuild_geometry(Size::new(800.0, 600.0));
        assert!(Arc::ptr_eq(&initial, &demo.luminous[0].points));

        demo.rebuild_geometry(Size::new(960.0, 720.0));
        assert!(!Arc::ptr_eq(&initial, &demo.luminous[0].points));
        assert_eq!(demo.size, Size::new(960.0, 720.0));
    }
}
