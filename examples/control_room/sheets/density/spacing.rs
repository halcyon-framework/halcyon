//! Live controls and nearby, ordinary dimension legends share their row allocations.

use super::*;
use halcyon::core::layout::Justification;

const LEGEND_WIDTH: f32 = 120.0;
const BRACKET_WIDTH: f32 = 12.0;
const LEGEND_GAP: f32 = 8.0;

pub(super) fn pump(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use super::super::super::presentation::dimension;

    let header = 30.0;
    let padding = 12.0;
    let row_gap = 6.0;
    let label_gap = 10.0;
    let control = Theme::dark_with_density(DensityMode::Regular).geometry.text_field.height;
    let viewport = compose::scroll(
        tree,
        parent,
        FlexParams::fixed(212.0),
        Size::new(388.0, 0.0),
        Flex::column().with_align_items(Alignment::Stretch).with_padding(compose::inset(padding, 4.0)),
    );
    let (_, body) = install(
        tree,
        viewport,
        panel_recipe(widget(Flex::column().with_align_items(Alignment::Stretch)).capture())
            .with_padding(Padding::zero())
            .with_theme_border(),
    )
    .expect("ordinary measured Pump frame");
    let pump = tree.resolve_widget(&body).expect("Pump contents");

    let line = compose::row(tree, pump, FlexParams::fixed(header), 0.0);
    let heading = compose::column(tree, line, FlexParams::new(1.0, 1.0, 1.0), 0.0);
    ui::header(tree, heading, "Pump P-2150A", "");
    legend(tree, line, header, "Header", true);

    let line = compose::row(tree, pump, FlexParams::fixed(22.0), 0.0);
    compose::put(tree, line, FlexSpacer::new(), FlexParams::new(1.0, 1.0, 1.0));
    legend(tree, line, padding, "Padding", false);

    let line = compose::flow(tree, pump, Flex::row().with_align_items(Alignment::Stretch), FlexParams::default());
    let content = compose::padded(tree, line, FlexParams::new(1.0, 1.0, 1.0), compose::inset(padding, padding), row_gap);
    let style = FormCaptionStyle::default();
    let reserve = FormCaptionReserve::new(["Target", "Rate"], style.clone())
        .expect("Pump captions")
        .with_spacing(0.0, label_gap)
        .expect("Pump caption gap");
    {
        let mut fields = Fields {
            shared,
            actions,
            ui,
            group: Group::Density,
        };
        for (caption, key, initial, min, max, unit) in [
            ("Target", "density.target", 58.5, 0.0, 100.0, "bar"),
            ("Rate", "density.rate", 2.0, 0.1, 10.0, "bar/min"),
        ] {
            let mut row = ui::FormRows::reserved(tree, content, reserve.clone(), style.clone(), 0.0).with_row_height(0.0, 0.0);
            row.number(&mut fields, caption, key, initial, min, max, 1, "", unit);
        }
    }

    let note = compose::flow(
        tree,
        line,
        Flex::row()
            .with_spacing(LEGEND_GAP)
            .with_align_items(Alignment::Stretch)
            .with_padding(compose::inset(0.0, padding)),
        FlexParams::fixed(LEGEND_WIDTH),
    );
    let brackets = compose::column(tree, note, FlexParams::fixed(BRACKET_WIDTH), 0.0);
    let control_row = bracket_row(tree, brackets, FlexParams::fixed(control));
    let span = dimension(tree, control_row, control, 8.0, true);
    let gap_row = bracket_row(tree, brackets, FlexParams::fixed(row_gap));
    dimension(tree, gap_row, row_gap, 8.0, true);
    let second_row = bracket_row(tree, brackets, FlexParams::fixed(control));
    dimension(tree, second_row, label_gap, 8.0, false);

    // Equal readable rows center the middle caption on the real inter-control gap.
    let labels = compose::column(tree, note, FlexParams::new(1.0, 1.0, 1.0), 0.0);
    let first = compose::row(tree, labels, FlexParams::new(1.0, 1.0, 1.0), 0.0);
    let label = ui::muted(tree, first, format!("{control:.0} Control"));
    for caption in [format!("{row_gap:.0} Row gap"), format!("{label_gap:.0} Label gap")] {
        let row = compose::row(tree, labels, FlexParams::new(1.0, 1.0, 1.0), 0.0);
        ui::muted(tree, row, caption);
    }
    let footer = compose::commands(tree, pump, 12.0);
    ui::tone(tree, footer, "Apply", halcyon::core::appearance::ButtonTone::Primary, actions, Command::Apply(Group::Density));

    let mut previous = control;
    ui.theme.push(Box::new(move |tree, theme, _| {
        let height = theme.geometry.text_field.height;
        if previous != height {
            tree.update_widget(&span, |span, effects| {
                span.fixed_height = Some(height);
                effects.invalidate_layout();
            })
            .expect("retained control dimension");
            for row in [control_row, second_row] {
                tree.set_flex(row, FlexParams::fixed(height));
            }
            tree.set_label_text(&label, format!("{height:.0} Control")).expect("current control metric");
            previous = height;
        }
    }));
}

fn legend(tree: &mut WidgetTree, parent: NodeId, span: f32, caption: &str, vertical: bool) {
    let row = compose::row(tree, parent, FlexParams::fixed(LEGEND_WIDTH), LEGEND_GAP);
    let mark = bracket_row(tree, row, FlexParams::fixed(BRACKET_WIDTH));
    super::super::super::presentation::dimension(tree, mark, span, if vertical { 8.0 } else { BRACKET_WIDTH }, vertical);
    ui::muted(tree, row, format!("{span:.0} {caption}"));
}

fn bracket_row(tree: &mut WidgetTree, parent: NodeId, params: FlexParams) -> NodeId {
    compose::flow(tree, parent, Flex::row().with_align_items(Alignment::Center).with_justify_content(Justification::Center), params)
}
