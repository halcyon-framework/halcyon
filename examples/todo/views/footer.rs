use super::super::model::Counts;
use halcyon::{
    core::{
        composition::{build, flex, mount, widget},
        layout::{Alignment, EdgeInsets, FlexParams, Justification},
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    engines::cell_source::Severity,
    prelude::{Flex, Label},
    widgets::{divider::Divider, flex_spacer::FlexSpacer, progress_bar::ProgressBar, readout::LabelValueReadout},
};

pub(crate) struct FooterView {
    pub(crate) progress:   WidgetHandle<ProgressBar>,
    pub(crate) completion: WidgetHandle<Label>,
    pub(crate) matches:    WidgetHandle<Label>,
    pub(crate) status:     WidgetHandle<Label>,
    pub(crate) counts:     [WidgetHandle<LabelValueReadout>; 4],
}

impl FooterView {
    pub(crate) fn mount(tree: &mut WidgetTree, parent: NodeId, padding: f32) -> Self {
        let ((), view) = mount(
            tree,
            parent,
            flex(
                Flex::column().with_spacing(2.0),
                (
                    widget(Divider::horizontal()),
                    flex(
                        Flex::row()
                            .with_align_items(Alignment::Center)
                            .with_wrap()
                            .with_padding(EdgeInsets::new(4.0, padding, 4.0, padding))
                            .with_justify_content(Justification::End)
                            .with_spacing(8.0),
                        build(|footer| {
                            let (progress, completion, matches, status) = footer.mount(flex(
                                Flex::row().with_spacing(12.0).with_align_items(Alignment::Center),
                                build(|leading| {
                                    let (progress, completion) = leading.mount(
                                        flex(
                                            Flex::row().with_spacing(12.0).with_align_items(Alignment::Center),
                                            (
                                                widget(ProgressBar::new()).with_flex(FlexParams::fixed(158.0)).capture(),
                                                widget(Label::new("").with_size(12.0)).capture(),
                                            ),
                                        )
                                        .with_flex(FlexParams::fixed(320.0)),
                                    )?;

                                    let matches = leading.mount(widget(Label::new("").with_size(12.0)).capture())?;
                                    let status = leading.mount(widget(Label::new("").with_size(12.0)).capture())?;

                                    Ok((progress, completion, matches, status))
                                }),
                            ))?;

                            footer.mount(widget(FlexSpacer::new()).with_flex(FlexParams::flexible(1.0)))?;

                            let (total, today, overdue, completed) = footer.mount(flex(
                                Flex::row().with_spacing(8.0).with_align_items(Alignment::Center),
                                (
                                    widget(LabelValueReadout::new("Total", "0").with_severity(Severity::Neutral)).capture(),
                                    widget(LabelValueReadout::new("Today", "0").with_severity(Severity::Warning)).capture(),
                                    widget(LabelValueReadout::new("Overdue", "0").with_severity(Severity::Error)).capture(),
                                    widget(LabelValueReadout::new("Completed", "0").with_severity(Severity::Success)).capture(),
                                ),
                            ))?;

                            Ok(Self {
                                progress,
                                completion,
                                matches,
                                status,
                                counts: [total, today, overdue, completed],
                            })
                        }),
                    ),
                ),
            ),
        )
        .expect("TODO footer composition");

        view
    }

    pub(crate) fn project(&self, tree: &mut WidgetTree, counts: Counts, matching: usize, selected: usize, status: &str) {
        // NOTE: These handles are captured at mount and replaced together with the screen's mounted view.
        for (handle, value) in self.counts.iter().zip([counts.total, counts.today, counts.overdue, counts.completed]) {
            let value = value.to_string();

            tree.update_widget(handle, |readout, effects| {
                if readout.value() != value {
                    readout.set_value(value);
                    effects.invalidate_layout();
                }
            })
            .expect("current TODO footer readout mount");
        }

        let fraction = counts.progress();

        tree.update_widget(&self.progress, |progress, effects| {
            if progress.value() != fraction {
                progress.set_value(fraction);
                effects.invalidate_paint();
            }
        })
        .expect("current TODO footer progress mount");

        let mut selection = if selected == 1 { "1 task selected".into() } else { format!("{selected} tasks selected") };
        if !status.is_empty() {
            selection.push_str(" · ");
            selection.push_str(status);
        } else if matching == 0 {
            selection.push_str(" · No tasks match");
        }

        for (handle, text) in [
            (&self.completion, format!("{}/{} completed · {:.0}%", counts.completed, counts.total, fraction * 100.0)),
            (&self.matches, if matching == 1 { "1 matching task".into() } else { format!("{matching} matching tasks") }),
            (&self.status, selection),
        ] {
            tree.update_widget(handle, |label, effects| {
                if label.text != text {
                    label.set_text(text);
                    effects.invalidate_layout();
                }
            })
            .expect("current TODO footer caption mount");
        }
    }
}
