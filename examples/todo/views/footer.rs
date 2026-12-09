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
            tree.set_label_text(handle, text).expect("current TODO footer caption mount");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_footer_labels_retain_mounts_and_leave_equal_captions_clean() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let view = FooterView::mount(&mut tree, root, 12.0);
        let captions = [view.completion.clone(), view.matches.clone(), view.status.clone()];
        let progress = view.progress.clone();
        let readouts = view.counts.clone();
        let caption_nodes = captions.each_ref().map(|handle| tree.resolve_widget(handle).unwrap());
        let progress_node = tree.resolve_widget(&progress).unwrap();
        let readout_nodes = readouts.each_ref().map(|handle| tree.resolve_widget(handle).unwrap());
        let nodes = caption_nodes.into_iter().chain([progress_node]).chain(readout_nodes).collect::<Vec<_>>();
        let assert_mounts = |tree: &WidgetTree| {
            for (handle, node) in captions.iter().zip(caption_nodes) {
                assert_eq!(tree.resolve_widget(handle), Ok(node));
            }
            assert_eq!(tree.resolve_widget(&progress), Ok(progress_node));
            for (handle, node) in readouts.iter().zip(readout_nodes) {
                assert_eq!(tree.resolve_widget(handle), Ok(node));
            }
        };
        let caption_text = |tree: &WidgetTree| captions.each_ref().map(|handle| tree.read_widget(handle, |label| label.text.clone()).unwrap());
        let readout_values = |tree: &WidgetTree| {
            readouts
                .each_ref()
                .map(|handle| tree.read_widget(handle, |readout| readout.value().to_owned()).unwrap())
        };
        let counts = Counts {
            total:     4,
            today:     2,
            overdue:   1,
            completed: 1,
        };

        view.project(&mut tree, counts, 3, 1, "saved");
        assert_eq!(caption_text(&tree), ["1/4 completed · 25%", "3 matching tasks", "1 task selected · saved"]);
        assert_eq!(tree.read_widget(&progress, |progress| progress.value()), Ok(0.25));
        assert_eq!(readout_values(&tree), ["4", "2", "1", "1"]);
        assert_mounts(&tree);

        // Reset only fixture dirtiness; projection must leave equal controls clean.
        for &node in &nodes {
            let node = tree.node_mut(node).unwrap();
            node.dirty_layout = false;
            node.dirty_paint = false;
            node.dirty_composition = false;
        }
        view.project(&mut tree, counts, 3, 1, "saved");
        assert_eq!(caption_text(&tree), ["1/4 completed · 25%", "3 matching tasks", "1 task selected · saved"]);
        assert_mounts(&tree);
        for &node in &nodes {
            let node = tree.node(node).unwrap();
            assert!(!node.dirty_layout && !node.dirty_paint && !node.dirty_composition);
        }

        view.project(&mut tree, Counts { completed: 2, ..counts }, 0, 2, "");
        assert_eq!(caption_text(&tree), ["2/4 completed · 50%", "0 matching tasks", "2 tasks selected · No tasks match"]);
        assert_eq!(tree.read_widget(&progress, |progress| progress.value()), Ok(0.5));
        assert_eq!(readout_values(&tree), ["4", "2", "1", "2"]);
        assert_mounts(&tree);
        for node in caption_nodes {
            let node = tree.node(node).unwrap();
            assert!(node.dirty_layout && node.dirty_paint);
        }
        let progress = tree.node(progress_node).unwrap();
        assert!(!progress.dirty_layout && progress.dirty_paint);
        for node in &readout_nodes[..3] {
            let node = tree.node(*node).unwrap();
            assert!(!node.dirty_layout && !node.dirty_paint);
        }
        let completed = tree.node(readout_nodes[3]).unwrap();
        assert!(completed.dirty_layout && completed.dirty_paint);
    }
}
