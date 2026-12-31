//! One ordinary row allocation; only the real Slider takes variable width.

use super::*;
use halcyon::{
    core::{
        composition::{flex, widget},
        layout::FlexParams,
    },
    widgets::flex::Flex,
};

pub(crate) fn recipe(
    slider: Slider,
    input: TextField,
    editor_width: f32,
) -> impl halcyon::core::composition::Mount<Output = (WidgetHandle<Slider>, WidgetHandle<TextField>)> {
    flex(
        Flex::row().with_spacing(6.0),
        (widget(slider).with_flex(FlexParams::new(1.0, 1.0, 26.0)).capture(), widget(input).with_flex(FlexParams::new(0.0, 1.0, editor_width)).capture()),
    )
    .with_flex(FlexParams::new(1.0, 1.0, 26.0))
}

impl Fields<'_> {
    pub fn slider_number_with(
        &mut self,
        name: &'static str,
        initial: f64,
        min: f64,
        max: f64,
        decimals: usize,
        unit: &str,
        install: impl FnOnce(Slider, TextField) -> (WidgetHandle<Slider>, WidgetHandle<TextField>),
    ) -> (WidgetHandle<Slider>, WidgetHandle<TextField>) {
        let key = self.register(name, Value::Number(initial), Rule::Number { min, max, decimals });
        let slider = self.slider_control(key, min, max);
        let input = self.unit_number_control(key, "", unit);
        let (slider, input) = install(slider, input);
        self.observe_slider(&slider, key);
        self.observe_number(&input, key);
        (slider, input)
    }
}
