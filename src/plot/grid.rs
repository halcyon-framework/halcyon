// SPEC-HAL-296: Grid — Tick Calculation and Grid Line Geometry
//
// Calculates "nice" tick positions for axes and builds overlay
// vertices for grid lines. Drawn behind data series.

use crate::plot::series::candle::Vertex;
use crate::plot::transform::Transform;

/// Calculate nice tick positions for a range.
///
/// Returns evenly-spaced values at "nice" intervals (1, 2, 5, 10, 20, 50, etc.).
/// Ported from babylon-renderer scale.rs.
pub fn calculate_ticks(min: f64, max: f64, target_count: usize) -> Vec<f64> {
    if max <= min || target_count == 0 {
        return vec![];
    }

    let range = max - min;
    let rough_step = range / target_count as f64;

    // Find nice step size
    let magnitude = 10_f64.powf(rough_step.log10().floor());
    let normalized = rough_step / magnitude;

    let nice_step = if normalized < 1.5 {
        magnitude
    } else if normalized < 3.5 {
        2.0 * magnitude
    } else if normalized < 7.5 {
        5.0 * magnitude
    } else {
        10.0 * magnitude
    };

    let first_tick = (min / nice_step).ceil() * nice_step;
    let mut ticks = Vec::new();
    let mut tick = first_tick;

    while tick <= max {
        ticks.push(tick);
        tick += nice_step;
    }

    ticks
}

/// Build grid line vertices for the current viewport.
///
/// Returns overlay vertices ready for the crosshair pipeline.
/// Horizontal lines at Y tick positions, vertical lines at X tick positions.
/// Color is subtle dark grey to stay behind data.
pub fn build_grid_vertices(
    transform: &Transform,
    width_px: f32,
    height_px: f32,
    x_target_ticks: usize,
    y_target_ticks: usize,
    grid_color: [f32; 4],
) -> Vec<Vertex> {
    let color = grid_color;
    let line_width = 1.0_f32;
    let half_w = line_width * 0.5;

    let mut verts = Vec::new();

    // Horizontal grid lines (at Y tick positions)
    let y_ticks = calculate_ticks(transform.y_min, transform.y_max, y_target_ticks);
    for &tick_y in &y_ticks {
        let py = transform.y_to_px(tick_y).round();
        if py >= 0.0 && py <= height_px {
            verts.push(Vertex {
                position: [0.0, py - half_w],
                color,
            });
            verts.push(Vertex {
                position: [width_px, py - half_w],
                color,
            });
            verts.push(Vertex {
                position: [0.0, py + half_w],
                color,
            });
            verts.push(Vertex {
                position: [0.0, py + half_w],
                color,
            });
            verts.push(Vertex {
                position: [width_px, py - half_w],
                color,
            });
            verts.push(Vertex {
                position: [width_px, py + half_w],
                color,
            });
        }
    }

    // Vertical grid lines (at X tick positions)
    let x_ticks = calculate_ticks(transform.x_min, transform.x_max, x_target_ticks);
    for &tick_x in &x_ticks {
        let px = transform.x_to_px(tick_x).round();
        if px >= 0.0 && px <= width_px {
            verts.push(Vertex {
                position: [px - half_w, 0.0],
                color,
            });
            verts.push(Vertex {
                position: [px + half_w, 0.0],
                color,
            });
            verts.push(Vertex {
                position: [px - half_w, height_px],
                color,
            });
            verts.push(Vertex {
                position: [px - half_w, height_px],
                color,
            });
            verts.push(Vertex {
                position: [px + half_w, 0.0],
                color,
            });
            verts.push(Vertex {
                position: [px + half_w, height_px],
                color,
            });
        }
    }

    verts
}

/// Format a numeric value with adaptive precision.
///
/// Uses magnitude to choose decimal places. Axis-agnostic.
pub fn format_value(value: f64) -> String {
    let abs = value.abs();
    if abs < 0.000001 {
        format!("{:.8}", value)
    } else if abs < 0.01 {
        format!("{:.6}", value)
    } else if abs < 1.0 {
        format!("{:.4}", value)
    } else if abs < 100.0 {
        format!("{:.2}", value)
    } else if abs < 10000.0 {
        format!("{:.1}", value)
    } else {
        format!("{:.0}", value)
    }
}
