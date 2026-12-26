//! GPU pipelines and shader inputs for paths, analytic shapes and text.
//!
//! - [`path_pipeline`] provides GPU resources and vertex layouts for tessellated paths.
//! - [`shape_pipeline`] defines the analytic SDF shapes and their pipeline (SPEC-R-003).
//! - [`text_pipeline`] builds the grayscale atlas [`TextPipeline`](text_pipeline::TextPipeline)
//!   bundle, which includes the pipeline and its resource layout.
//!
//! The renderer owns buffer generation and draw routing.

pub(crate) mod analytic_surface;
pub mod path_pipeline;
pub mod shape_pipeline;
pub mod text_pipeline;
