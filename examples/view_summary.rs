//! One explicitly keyed calculation shared by text and determinate progress.
//!
//! Run with `cargo run --locked --example view_summary`. Complete next advances
//! a bounded prefix of immutable job sizes. Toggle details changes presentation
//! without changing the summary key. Equal keys must cover every summary input.

use halcyon::{core::composition::Memoized, prelude::*};

struct Batch {
    jobs:      [u32; 4],
    completed: usize,
    details:   bool,
}

impl Batch {
    fn new() -> Self {
        Self {
            jobs:      [3, 5, 8, 13],
            completed: 0,
            details:   false,
        }
    }

    fn complete_next(&mut self) {
        if self.completed < self.jobs.len() {
            self.completed += 1;
        }
    }

    fn summarize(&self) -> Summary {
        let total = self.jobs.iter().copied().sum();
        let done = self.jobs[..self.completed].iter().copied().sum();
        Summary { done, total }
    }
}

struct Summary {
    done:  u32,
    total: u32,
}

impl Summary {
    fn progress(&self) -> f32 {
        if self.total == 0 { 0.0 } else { self.done as f32 / self.total as f32 }
    }
}

fn batch_view() -> View<Batch> {
    View::new(Batch::new(), |view| {
        view.layout(Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(12.0));
        view.button("Complete next").on_click(Batch::complete_next);
        view.button("Toggle details").on_click(|batch| batch.details = !batch.details);
        // SPEC-HAL-427 INV-427-KEY. These job sizes never change in this model,
        // so its bounded completed prefix covers all varying summary inputs.
        let summary = Memoized::new(|batch: &Batch| batch.completed, Batch::summarize);
        view.label(summary.map(|summary| format!("{} of {} work units complete", summary.done, summary.total)));
        view.progress(summary.map(Summary::progress));
        view.label(|batch| {
            if batch.details {
                format!("{} of {} jobs complete", batch.completed, batch.jobs.len())
            } else {
                "Details hidden".into()
            }
        });
    })
}

#[cfg(not(test))]
fn main() {
    App::new(AppConfig::new("Shared summary").with_size(440.0, 300.0)).run(batch_view());
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn screen() -> impl Screen {
        batch_view()
    }

    #[test]
    fn view_summary_bounded_prefix_counts_weighted_work() {
        let mut batch = Batch::new();
        batch.complete_next();
        batch.complete_next();
        let summary = batch.summarize();
        assert_eq!((summary.done, summary.total), (8, 29));
        assert_eq!(summary.progress(), 8.0 / 29.0);
        for _ in 0..8 {
            batch.complete_next();
        }
        assert_eq!(batch.completed, 4);
        assert_eq!(batch.summarize().progress(), 1.0);
    }
}
