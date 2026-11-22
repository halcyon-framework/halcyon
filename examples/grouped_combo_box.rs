//! Two sections of synthetic options. The form uses the same ComboBox and
//! Resolver on desktop, in a browser, and on native iOS.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::{EdgeInsets, FlexParams};
use halcyon::core::widget::Widget;
use halcyon::model::default_selection_resolver::DefaultSelectionResolver;
use halcyon::model::selection_resolver::{OptionId, ResolverHandle};
use halcyon::prelude::{Flex, Label, ScrollArea, TextField};
use halcyon::widgets::{ComboBox, OptionGroupBoundary, text_area::TextArea};

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn main() {
    run_grouped_combo_box();
}

pub(crate) fn run_grouped_combo_box() {
    App::new(AppConfig::new("Grouped ComboBox").with_size(390.0, 460.0)).run(GroupedForm {
        placeholder: Label::new(""),
        rebuild: true,
    });
}

struct GroupedForm {
    placeholder: Label,
    rebuild: bool,
}

impl Screen for GroupedForm {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let scroll = cx.mount_child(Box::new(ScrollArea::new_unwired()));
        let body = cx.tree.add_child(
            scroll,
            Box::new(
                Flex::column()
                    .with_padding(EdgeInsets::all(20.0))
                    .with_spacing(12.0),
            ),
            None,
            0,
        );
        cx.tree
            .node_mut(scroll)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);

        let labels: Vec<_> = (1..=249)
            .map(|index| format!("Option {index:03}"))
            .collect();
        let options: Vec<_> = labels
            .iter()
            .enumerate()
            .map(|(index, label)| {
                (
                    OptionId::from_raw(10_000 + index as u64 * 17),
                    label.as_str(),
                )
            })
            .collect();
        let groups = [
            OptionGroupBoundary {
                start_index: 0,
                title: "EU / EEA",
            },
            OptionGroupBoundary {
                start_index: 30,
                title: "Other countries and territories",
            },
        ];
        let mut countries = ComboBox::new(ResolverHandle::new(DefaultSelectionResolver::strict()));
        countries.set_text_input_enabled(false);
        countries
            .set_grouped_projection(&options, &groups, None, 0, 8)
            .expect("valid example projection");

        let controls: [(Box<dyn Widget>, f32); 6] = [
            (Box::new(Label::new("Name")), 23.0),
            (
                Box::new(TextField::new().with_placeholder("Type your name")),
                38.0,
            ),
            (Box::new(Label::new("Country")), 23.0),
            (Box::new(countries), 38.0),
            (Box::new(Label::new("Notes")), 23.0),
            (Box::new(TextArea::new()), 300.0),
        ];
        for (widget, height) in controls {
            let node = cx.tree.add_child(body, widget, None, 0);
            cx.tree.set_flex(node, FlexParams::fixed(height));
        }
        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}
