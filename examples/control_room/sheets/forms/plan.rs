//! Paired measured captions and ordinary resident worksheet tables.

use super::*;
use halcyon::{
    core::{
        composition::{flex, group_box, mount as install, widget},
        layout::{Alignment, EdgeInsets, FlexParams},
        widget_tree::NodeId,
    },
    widgets::{
        flex::Flex,
        form_row::{FormCaptionReserve, FormCaptionStyle},
    },
};

fn columns(grid: &mut GridBuilder<'_>, bounds: halcyon::core::math::RectF) -> [NodeId; 2] {
    let parent = grid.reserve(bounds, Fit::FixedHeight);
    let (left, right) = install(
        grid.tree,
        parent,
        flex(
            Flex::row().with_spacing(29.0).with_padding(EdgeInsets {
                left:   17.0,
                right:  18.0,
                top:    0.0,
                bottom: 0.0,
            }),
            (
                widget(Flex::column().with_align_items(Alignment::Stretch))
                    .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                    .capture(),
                widget(Flex::column().with_align_items(Alignment::Stretch))
                    .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                    .capture(),
            ),
        ),
    )
    .expect("ordinary equal form columns");
    [
        grid.tree.resolve_widget(&left).expect("left form"),
        grid.tree.resolve_widget(&right).expect("right form"),
    ]
}

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let mut frame = pane(grid, rect(560.0, 0.0, 820.0, 1016.0), Surface::Pane);
    ui::header(&mut frame, 0.0, 820.0, "Two-column form", "");
    let mut f = Fields {
        shared,
        actions,
        ui,
        group: Group::Plan,
    };
    let selected = f.tabs(&mut frame, rect(0.0, 30.0, 820.0, 28.0), "plan.tab", &["Plan setup", "Beams", "Optimisation", "Evaluation"], 0, Group::Session);
    let pages = f.ui.tabs(&mut frame, rect(0.0, 58.0, 820.0, 958.0), FieldKey("plan.tab"), 4, selected);
    let mut body = GridBuilder::scrolling_child(frame.tree, pages[0], 820.0, 958.0, 820.0, Surface::Pane).with_offset(0.0, -98.0);
    const CAPTIONS: &[&str] = &[
        "Patient ID",
        "Intent",
        "Plan name",
        "Physician",
        "Treatment site",
        "Planner",
        "Target",
        "Prescribe to",
        "Total dose",
        "Dose per fraction",
        "Fractions",
        "Schedule",
        "Machine",
        "Dose engine",
        "Energy",
        "Dose grid",
        "Technique",
        "Isocenter",
    ];
    let style = FormCaptionStyle::default();
    let reserve = FormCaptionReserve::new(CAPTIONS.iter().copied(), style.clone())
        .expect("worksheet captions")
        .with_spacing(0.0, 10.0)
        .expect("worksheet spacing");
    ui::rule(&mut body, 119.0, 820.0, "PATIENT AND PLAN");
    let pair = columns(&mut body, rect(0.0, 131.0, 820.0, 96.0));
    {
        let mut rows = ui::FormRows::reserved(body.tree, pair[0], reserve.clone(), style.clone(), 0.0);
        rows.text(&mut f, "Patient ID", "plan.patient", "RT-26-08814", true);
        rows.text(&mut f, "Plan name", "plan.name", "HN_VMAT_60Gy", true);
        rows.text(&mut f, "Treatment site", "plan.site", "Head and neck · oropharynx", true);
    }
    {
        let mut rows = ui::FormRows::reserved(body.tree, pair[1], reserve.clone(), style.clone(), 0.0);
        rows.segments(&mut f, "Intent", "plan.intent", &["Curative", "Palliative"], 0);
        rows.choice(&mut f, "Physician", "plan.physician", &["Physician 1", "Physician 2"], 0);
        rows.choice(&mut f, "Planner", "plan.planner", &["Planner 1", "Shift lead"], 0);
    }
    ui::rule(&mut body, 245.0, 820.0, "PRESCRIPTION");
    let pair = columns(&mut body, rect(0.0, 257.0, 820.0, 96.0));
    {
        let mut rows = ui::FormRows::reserved(body.tree, pair[0], reserve.clone(), style.clone(), 0.0);
        rows.choice(&mut f, "Target", "plan.target", &["PTV 60", "PTV 54"], 0);
        rows.number(&mut f, "Total dose", "plan.total", 60.0, 0.0, 100.0, 2, "", "Gy");
        rows.number(&mut f, "Fractions", "plan.fractions", 30.0, 1.0, 100.0, 0, "", "fx");
    }
    {
        let mut rows = ui::FormRows::reserved(body.tree, pair[1], reserve.clone(), style.clone(), 0.0);
        rows.choice(&mut f, "Prescribe to", "plan.prescribe", &["Median dose (D50%)", "Reference point"], 0);
        rows.number(&mut f, "Dose per fraction", "plan.per_fraction", 2.0, 0.0, 100.0, 2, "", "Gy");
        rows.choice(&mut f, "Schedule", "plan.schedule", &["5 fx per week", "4 fx per week"], 0);
    }
    ui::rule(&mut body, 372.0, 820.0, "DELIVERY");
    let pair = columns(&mut body, rect(0.0, 383.0, 820.0, 96.0));
    {
        let mut rows = ui::FormRows::reserved(body.tree, pair[0], reserve.clone(), style.clone(), 0.0);
        rows.choice(&mut f, "Machine", "plan.machine", &["Linac 2 · LX-6", "Linac 1 · LX-4"], 0);
        rows.segments(&mut f, "Energy", "plan.energy", &["6 MV", "10 MV", "6 FFF"], 0);
        rows.choice(&mut f, "Technique", "plan.technique", &["VMAT 2 arcs", "Static fields"], 0);
    }
    {
        let mut rows = ui::FormRows::reserved(body.tree, pair[1], reserve, style.clone(), 0.0).with_body_minimum(246.0);
        rows.choice(&mut f, "Dose engine", "plan.engine", &["Sample model A", "Sample model B"], 0);
        for (caption, keys, initial, decimals) in [
            ("Dose grid", ["plan.grid.x", "plan.grid.y", "plan.grid.z"], [0.25; 3], 2),
            ("Isocenter", ["plan.iso.x", "plan.iso.y", "plan.iso.z"], [0.4, -1.8, 12.6], 1),
        ] {
            let parent = rows.flow(caption);
            for (index, key) in keys.into_iter().enumerate() {
                f.number_in(rows.tree, parent, key, initial[index], -1000.0, 1000.0, decimals, "", "cm");
            }
        }
    }

    ui::rule(&mut body, 498.0, 820.0, "CLINICAL GOALS");
    numeric_rows::goals(&mut body, rect(17.0, 513.0, 786.0, 218.0), &mut f);
    ui::rule(&mut body, 756.0, 820.0, "ROBUSTNESS AND IMAGING");
    let reserve = FormCaptionReserve::new(["Lateral", "Vertical", "Longitudinal", "Protocol", "Match to", "Tolerance"], style.clone())
        .expect("imaging captions")
        .with_spacing(5.0, 10.0)
        .expect("imaging spacing");
    let pair = columns(&mut body, rect(0.0, 774.0, 820.0, 159.0));
    let mut contents = Vec::new();
    for (parent, title) in pair.into_iter().zip(["SETUP UNCERTAINTY", "IMAGE GUIDANCE"]) {
        let content = install(body.tree, parent, group_box(title, widget(Flex::column().with_align_items(Alignment::Stretch)).capture()).with_padding(7.0))
            .expect("ordinary framed worksheet group");
        contents.push(body.tree.resolve_widget(&content).expect("framed group content"));
    }
    {
        let mut rows = ui::FormRows::reserved(body.tree, contents[0], reserve.clone(), style.clone(), 5.0);
        let parent = rows.root;
        // The check keeps its integrated activation caption and independent field.
        f.check_with("plan.robust", "Use setup uncertainty", true, |control| {
            install(
                rows.tree,
                parent,
                flex(
                    Flex::row().with_align_items(Alignment::Center).with_padding(EdgeInsets {
                        left:   5.0,
                        right:  5.0,
                        top:    3.0,
                        bottom: 3.0,
                    }),
                    (widget(control).capture(),),
                ),
            )
            .expect("setup check")
            .0
        });
        for (caption, key) in [
            ("Lateral", "plan.uncertainty.lateral"),
            ("Vertical", "plan.uncertainty.vertical"),
            ("Longitudinal", "plan.uncertainty.longitudinal"),
        ] {
            rows.number(&mut f, caption, key, 0.3, 0.0, 20.0, 2, "", "cm");
        }
    }
    {
        let mut rows = ui::FormRows::reserved(body.tree, contents[1], reserve, style, 5.0);
        rows.choice(&mut f, "Protocol", "plan.imaging", &["Daily image review", "At setup"], 0);
        f.radios_with("plan.match", &["Bone", "Soft tissue"], 0, |control| rows.add("Match to", widget(control).capture()));
        rows.number(&mut f, "Tolerance", "plan.tolerance", 0.2, 0.0, 20.0, 2, "", "cm");
        let parent = rows.root;
        f.check_with("plan.review_match", "Review match before acceptance", true, |control| {
            install(
                rows.tree,
                parent,
                flex(
                    Flex::row().with_align_items(Alignment::Center).with_padding(EdgeInsets {
                        left:   5.0,
                        right:  5.0,
                        top:    3.0,
                        bottom: 3.0,
                    }),
                    (widget(control).capture(),),
                ),
            )
            .expect("review check")
            .0
        });
    }
    ui::rule(&mut body, 944.0, 820.0, "NOTES");
    f.area(&mut body, rect(17.0, 964.0, 786.0, 42.0), "plan.notes", "Fictitious worksheet. Not clinical guidance.");
    ui::button(&mut body, rect(17.0, 1016.0, 150.0, 26.0), "Load template", actions, Command::Template(Group::Plan));
    ui::button(&mut body, rect(555.0, 1016.0, 110.0, 26.0), "Cancel", actions, Command::Revert(Group::Plan));
    ui::tone(&mut body, rect(677.0, 1016.0, 126.0, 26.0), "Save plan", ButtonTone::Primary, actions, Command::Apply(Group::Plan));
    body.finish();
    super::super::plan_tabs::mount(frame.tree, &pages, shared, actions, f.ui);
    frame.finish();
}
