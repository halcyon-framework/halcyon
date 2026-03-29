//! RFC-HAL-296: Plot Demo
//!
//! Proof-of-rendering for the Plot system:
//! - CandleSeries with 200 mock candles (random walk)
//! - Offscreen texture rendering via Plot
//! - Image quad display via Halcyon's image pipeline
//!
//! This is a low-level demo (no App/Screen framework).
//! Escape to exit.

use halcyon::compositor::{Compositor, SceneKey};
use halcyon::core::math::RectF;
use halcyon::core::scene::{Color, SceneBuilder};
use halcyon::plot::{CandleSeries, Plot, RenderCandle, ViewState};
use halcyon::renderer::DrawPlanBuilder;
use halcyon::renderer::wgpu_renderer::WgpuRenderer;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 800;

fn main() {
    println!("=== RFC-HAL-296: Plot Demo ===");
    println!("200 candles rendered via CandleSeries + offscreen texture");
    println!("Escape to exit.");

    let event_loop = EventLoop::new().unwrap();
    let mut app = PlotDemoApp::default();
    event_loop.run_app(&mut app).unwrap();
}

/// Generate mock candle data with a random walk.
fn generate_candles(count: usize, base_price: f64) -> Vec<RenderCandle> {
    let mut candles = Vec::with_capacity(count);
    let mut price = base_price;
    let interval = 60.0; // 1 unit per candle

    for i in 0..count {
        let x_open = i as f64 * interval;
        let x_close = x_open + interval;

        // Pseudo-random walk
        let r1 = ((i * 1103515245 + 12345) % 2147483648) as f64 / 2147483648.0;
        let r2 = ((i * 134775813 + 1) % 2147483648) as f64 / 2147483648.0;
        let r3 = ((i * 1664525 + 1013904223) % 2147483648) as f64 / 2147483648.0;

        let volatility = 0.005 + r2 * 0.015;
        let open = price;
        let close = price * (1.0 + (r1 - 0.5) * volatility);
        let body_top = open.max(close);
        let body_bottom = open.min(close);
        let body_size = (body_top - body_bottom).max(price * 0.0001);
        let high = body_top + body_size * r3 * 2.0;
        let low = body_bottom - body_size * r2 * 2.0;

        candles.push(RenderCandle {
            x_open,
            x_close,
            high,
            low,
            body_top,
            body_bottom,
            is_up: close >= open,
        });

        price = close;
    }

    candles
}

#[derive(Default)]
struct PlotDemoApp {
    state: Option<DemoState>,
}

struct DemoState {
    window: Arc<Window>,
    renderer: WgpuRenderer,
    draw_plan_builder: DrawPlanBuilder,
    compositor: Compositor,
    surface_id: halcyon::compositor::SurfaceId,
    plot: Plot,
}

impl ApplicationHandler for PlotDemoApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }

        let window = Arc::new(
            event_loop
                .create_window(
                    WindowAttributes::default()
                        .with_title("RFC-HAL-296: Plot Demo")
                        .with_inner_size(winit::dpi::PhysicalSize::new(WIDTH, HEIGHT)),
                )
                .unwrap(),
        );

        let mut renderer = pollster::block_on(WgpuRenderer::new(window.clone(), WIDTH, HEIGHT));
        let gpu = renderer.gpu_resources();

        // Surface setup
        let wgpu_surface = renderer.create_surface_for_window(window.clone());
        let viewport = RectF::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32);
        let mut compositor = Compositor::new(viewport);
        let surface_id = compositor.create_surface(0, viewport, SceneKey::BASE);
        renderer
            .register_render_target(
                surface_id,
                wgpu_surface,
                (WIDTH, HEIGHT),
                window.scale_factor() as f32,
            )
            .expect("register_render_target failed");

        // Create candle data
        let candles = generate_candles(200, 100.0);

        // Compute view bounds from data
        let x_min = candles.first().map(|c| c.x_open).unwrap_or(0.0);
        let x_max = candles.last().map(|c| c.x_close).unwrap_or(1.0);
        let y_min = candles.iter().map(|c| c.low).fold(f64::INFINITY, f64::min);
        let y_max = candles
            .iter()
            .map(|c| c.high)
            .fold(f64::NEG_INFINITY, f64::max);
        let y_pad = (y_max - y_min) * 0.05;

        // Create CandleSeries
        let mut series = CandleSeries::new();
        series.set_candles(candles);

        // Create Plot
        let mut plot = Plot::new()
            .with_gpu_resources(gpu)
            .with_view_state(ViewState::new(x_min, x_max, y_min - y_pad, y_max + y_pad))
            .add_series(Box::new(series));

        // Initialize GPU resources and render first frame
        plot.init_rendering(WIDTH, HEIGHT);
        plot.render();

        // Register the offscreen texture with the renderer
        plot.register_texture(&mut renderer);

        let draw_plan_builder = DrawPlanBuilder::new();

        self.state = Some(DemoState {
            window,
            renderer,
            draw_plan_builder,
            compositor,
            surface_id,
            plot,
        });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let state = match self.state.as_mut() {
            Some(s) => s,
            None => return,
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.physical_key
                    == winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Escape)
                {
                    event_loop.exit();
                }
            }
            WindowEvent::RedrawRequested => {
                // Render Plot to offscreen texture
                state.plot.render();

                // Build Halcyon scene with dark background + image quad
                let mut builder = SceneBuilder::new();
                builder.push_rect(
                    RectF::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32),
                    Color::from_srgb(0.08, 0.08, 0.10, 1.0),
                    0,
                    None,
                );

                // Display Plot's offscreen texture as image quad
                builder.push_image(
                    RectF::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32),
                    state.plot.texture_id(),
                    RectF::new(0.0, 0.0, 1.0, 1.0),
                    Color::WHITE,
                    1,
                    None,
                );

                let scene = builder.build();

                // Compile and render
                let surface_stack = state.compositor.snapshot_multi();
                let mut surface_scenes = std::collections::HashMap::new();
                surface_scenes.insert(state.surface_id, scene);
                let fc = state.renderer.frame_counter();
                let draw_plan = state.draw_plan_builder.build_multi(
                    &surface_scenes,
                    surface_stack,
                    state.renderer.mesh_cache(),
                    1.0,
                    fc,
                );

                match state.renderer.compile_multi(&draw_plan) {
                    Ok(Some(compiled)) => {
                        let outputs = state.renderer.render_multi(compiled);
                        for output in outputs {
                            state.renderer.submit_and_present(output);
                        }
                        state.renderer.advance_frame();
                    }
                    Ok(None) => {}
                    Err(e) => eprintln!("compile_multi error: {:?}", e),
                }
            }
            _ => {}
        }

        state.window.request_redraw();
    }
}
