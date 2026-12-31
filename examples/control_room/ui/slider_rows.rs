//! One ordinary row allocation; only the real Slider takes variable width.

use super::*;
use halcyon::{
    core::{
        composition::{flex, mount as install, widget},
        layout::FlexParams,
    },
    widgets::flex::Flex,
};

pub(crate) fn mount(
    grid: &mut GridBuilder<'_>,
    bounds: RectF,
    editor_width: f32,
    slider: Slider,
    input: TextField,
) -> (WidgetHandle<Slider>, WidgetHandle<TextField>) {
    let parent = grid.reserve(bounds, Fit::Control);
    install(
        grid.tree,
        parent,
        flex(
            Flex::row().with_spacing(6.0),
            (
                widget(slider).with_flex(FlexParams::new(1.0, 1.0, 26.0)).capture(),
                widget(input).with_flex(FlexParams::new(0.0, 1.0, editor_width)).capture(),
            ),
        ),
    )
    .expect("ordinary slider and numeric editor row")
}

impl Fields<'_> {
    pub fn slider_number(
        &mut self,
        grid: &mut GridBuilder<'_>,
        bounds: RectF,
        name: &'static str,
        initial: f64,
        min: f64,
        max: f64,
        decimals: usize,
        unit: &str,
    ) -> (WidgetHandle<Slider>, WidgetHandle<TextField>) {
        let key = self.register(name, Value::Number(initial), Rule::Number { min, max, decimals });
        let slider = self.slider_control(key, min, max);
        let input = self.unit_number_control(key, "", unit);
        let (slider, input) = mount(grid, bounds, 96.0, slider, input);
        self.observe_slider(&slider, key);
        self.observe_number(&input, key);
        (slider, input)
    }
}
