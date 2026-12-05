use super::batcher::GradientStopData;
use bytemuck::{Pod, Zeroable};

/// R-012 shader stop. Its color is already premultiplied in linear space.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct GradientStopUniform {
    color:   [f32; 4],
    offset:  f32,
    padding: [f32; 3],
}

impl From<GradientStopData> for GradientStopUniform {
    fn from(stop: GradientStopData) -> Self {
        Self {
            color:   stop.color,
            offset:  stop.offset,
            padding: [0.0; 3],
        }
    }
}
