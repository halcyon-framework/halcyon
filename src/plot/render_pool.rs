// SPEC-HAL-296 §22.6: PlotRenderPool — Shared worker thread pool.
//
// Adaptive pool size: min(cpus - 2, 4).
// MPMC via crossbeam — any worker renders any Plot.
// Stale job skipping via generation counters.

use crate::plot::market_detail::{MarketDetailLink, MarketDetailReferenceLine};
use crate::plot::renderer::{PlotRenderer, RenderParams};
use crate::plot::view_state::ViewState;
use std::sync::{Arc, Mutex};

pub(crate) struct CompletedRenderPublication {
    pub generation: u64,
    pub view_state: ViewState,
    pub market_detail_publication: Option<(MarketDetailLink, Option<MarketDetailReferenceLine>)>,
}

impl CompletedRenderPublication {
    pub(crate) fn publish(self, rendered_view_state: &Arc<Mutex<Option<ViewState>>>) {
        if let Ok(mut view_state) = rendered_view_state.lock() {
            *view_state = Some(self.view_state.clone());
        }
        if let Some((link, reference)) = self.market_detail_publication {
            link.set_presented_frame(self.view_state.y_min, self.view_state.y_max, reference);
        }
    }
}

/// A render job submitted by a Plot to the shared pool.
struct RenderJob {
    renderer: Arc<Mutex<PlotRenderer>>,
    params: RenderParams,
    generation: u64,
    series_generation: u64,
    completed_render: Arc<Mutex<Option<CompletedRenderPublication>>>,
    market_detail_publication: Option<(MarketDetailLink, Option<MarketDetailReferenceLine>)>,
}

/// Shared pool of worker threads for Plot rendering.
pub struct PlotRenderPool {
    job_tx: crossbeam_channel::Sender<RenderJob>,
    _workers: Vec<std::thread::JoinHandle<()>>,
}

impl PlotRenderPool {
    pub fn new() -> Self {
        let size = Self::pool_size();
        let (tx, rx) = crossbeam_channel::unbounded();

        let mut workers = Vec::with_capacity(size);
        for i in 0..size {
            let rx = rx.clone();
            workers.push(
                std::thread::Builder::new()
                    .name(format!("plot-pool-{}", i))
                    .spawn(move || Self::worker_loop(rx))
                    .expect("failed to spawn pool worker"),
            );
        }

        #[cfg(test)]
        crate::renderer::custom_render_pass::audit::record_worker_pool(size);

        Self {
            job_tx: tx,
            _workers: workers,
        }
    }

    pub(crate) fn submit(
        &self,
        renderer: Arc<Mutex<PlotRenderer>>,
        params: RenderParams,
        generation: u64,
        series_generation: u64,
        completed_render: Arc<Mutex<Option<CompletedRenderPublication>>>,
        market_detail_publication: Option<(MarketDetailLink, Option<MarketDetailReferenceLine>)>,
    ) {
        let _ = self.job_tx.send(RenderJob {
            renderer,
            params,
            generation,
            series_generation,
            completed_render,
            market_detail_publication,
        });
    }

    pub(crate) fn resize(
        renderer: &Arc<Mutex<PlotRenderer>>,
        width: u32,
        height: u32,
    ) -> crate::renderer::custom_render_pass::CustomRenderPassResult<()> {
        let mut r = renderer.lock().unwrap();
        r.resize(width, height)
    }

    fn pool_size() -> usize {
        let cpus = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let available = cpus.saturating_sub(2).max(1);
        available.min(4)
    }

    fn worker_loop(rx: crossbeam_channel::Receiver<RenderJob>) {
        while let Ok(first_job) = rx.recv() {
            // Batch-drain: grab everything currently queued.
            // During fast pan, dozens of stale jobs accumulate.
            // Draining is microseconds vs milliseconds of stale renders.
            let mut batch = Vec::with_capacity(32);
            batch.push(first_job);
            while let Ok(job) = rx.try_recv() {
                batch.push(job);
            }

            // Deduplicate by renderer: keep only the highest generation.
            // Use Arc pointer as identity key. Linear scan is fine for
            // ≤20 unique renderers.
            let mut latest: Vec<RenderJob> = Vec::with_capacity(batch.len().min(32));
            for job in batch {
                let ptr = Arc::as_ptr(&job.renderer) as usize;
                if let Some(existing) = latest
                    .iter_mut()
                    .find(|j| Arc::as_ptr(&j.renderer) as usize == ptr)
                {
                    if job.generation > existing.generation {
                        *existing = job;
                    }
                } else {
                    latest.push(job);
                }
            }

            // Render each unique renderer with its latest params
            for job in latest {
                let mut renderer = job.renderer.lock().unwrap();

                // Double-check: another worker may have rendered a newer
                // generation between our drain and this lock acquisition
                if !render_job_is_coherent(
                    renderer.last_rendered_generation(),
                    renderer.series_generation(),
                    job.generation,
                    job.series_generation,
                    renderer.presentation_pending(),
                ) {
                    continue;
                }

                if !renderer.render(&job.params) {
                    continue;
                }
                renderer.set_last_rendered_generation(job.generation);

                let mut completed = job
                    .completed_render
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                *completed = Some(CompletedRenderPublication {
                    generation: job.generation,
                    view_state: job.params.view_state,
                    market_detail_publication: job.market_detail_publication,
                });
            }
        }
    }
}

fn render_job_is_coherent(
    last_rendered_generation: u64,
    renderer_series_generation: u64,
    job_generation: u64,
    job_series_generation: u64,
    presentation_pending: bool,
) -> bool {
    job_generation > last_rendered_generation
        && renderer_series_generation == job_series_generation
        && !presentation_pending
}

#[cfg(test)]
pub(crate) fn render_job_is_coherent_for_test(
    last_rendered_generation: u64,
    renderer_series_generation: u64,
    job_generation: u64,
    job_series_generation: u64,
    presentation_pending: bool,
) -> bool {
    render_job_is_coherent(
        last_rendered_generation,
        renderer_series_generation,
        job_generation,
        job_series_generation,
        presentation_pending,
    )
}
