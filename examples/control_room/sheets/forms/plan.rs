//! The paired worksheet uses the reference's global grid after the shared 98px chrome.

use super::*;

fn caption(grid: &mut GridBuilder<'_>, x: f32, y: f32, text: &str) {
    ui::caption(grid, rect(x, y, 112.0, 26.0), text);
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
    // The title strip, pane heading and tabs end at global y=98. Every y below
    // is a global board coordinate; apply that translation exactly once.
    let mut body = GridBuilder::scrolling_child(frame.tree, pages[0], 820.0, 958.0, 820.0, Surface::Pane).with_offset(0.0, -98.0);
    body.caption_columns(&[(rect(17.0, 134.0, 378.0, 342.0), 139.0), (rect(424.0, 134.0, 378.0, 342.0), 546.0)]);
    body.caption_columns(&[(rect(29.0, 830.0, 354.0, 90.0), 171.0), (rect(436.0, 798.0, 354.0, 90.0), 558.0)]);
    ui::rule(&mut body, 119.0, 820.0, "PATIENT AND PLAN");
    caption(&mut body, 17.0, 134.0, "Patient ID");
    f.text(&mut body, rect(139.0, 134.0, 256.0, 26.0), "plan.patient", "RT-26-08814", true);
    caption(&mut body, 424.0, 134.0, "Intent");
    f.segments(&mut body, rect(546.0, 134.0, 256.0, 26.0), "plan.intent", &["Curative", "Palliative"], 0);
    caption(&mut body, 17.0, 166.0, "Plan name");
    f.text(&mut body, rect(139.0, 166.0, 256.0, 26.0), "plan.name", "HN_VMAT_60Gy", true);
    caption(&mut body, 424.0, 166.0, "Physician");
    f.choice(&mut body, rect(546.0, 166.0, 256.0, 26.0), "plan.physician", &["Physician 1", "Physician 2"], 0);
    caption(&mut body, 17.0, 198.0, "Treatment site");
    f.text(&mut body, rect(139.0, 198.0, 256.0, 26.0), "plan.site", "Head and neck · oropharynx", true);
    caption(&mut body, 424.0, 198.0, "Planner");
    f.choice(&mut body, rect(546.0, 198.0, 256.0, 26.0), "plan.planner", &["Planner 1", "Shift lead"], 0);

    ui::rule(&mut body, 245.0, 820.0, "PRESCRIPTION");
    caption(&mut body, 17.0, 260.0, "Target");
    f.choice(&mut body, rect(139.0, 260.0, 256.0, 26.0), "plan.target", &["PTV 60", "PTV 54"], 0);
    caption(&mut body, 424.0, 260.0, "Prescribe to");
    f.choice(&mut body, rect(546.0, 260.0, 256.0, 26.0), "plan.prescribe", &["Median dose (D50%)", "Reference point"], 0);
    caption(&mut body, 17.0, 292.0, "Total dose");
    f.unit_number(&mut body, rect(139.0, 292.0, 256.0, 26.0), "plan.total", 60.0, 0.0, 100.0, 2, "", "Gy");
    caption(&mut body, 424.0, 292.0, "Dose per fraction");
    f.unit_number(&mut body, rect(546.0, 292.0, 256.0, 26.0), "plan.per_fraction", 2.0, 0.0, 100.0, 2, "", "Gy");
    caption(&mut body, 17.0, 324.0, "Fractions");
    f.unit_number(&mut body, rect(139.0, 324.0, 256.0, 26.0), "plan.fractions", 30.0, 1.0, 100.0, 0, "", "fx");
    caption(&mut body, 424.0, 324.0, "Schedule");
    f.choice(&mut body, rect(546.0, 324.0, 256.0, 26.0), "plan.schedule", &["5 fx per week", "4 fx per week"], 0);

    ui::rule(&mut body, 372.0, 820.0, "DELIVERY");
    caption(&mut body, 17.0, 386.0, "Machine");
    f.choice(&mut body, rect(139.0, 386.0, 256.0, 26.0), "plan.machine", &["Linac 2 · LX-6", "Linac 1 · LX-4"], 0);
    caption(&mut body, 424.0, 386.0, "Dose engine");
    f.choice(&mut body, rect(546.0, 386.0, 256.0, 26.0), "plan.engine", &["Sample model A", "Sample model B"], 0);
    caption(&mut body, 17.0, 418.0, "Energy");
    f.segments(&mut body, rect(139.0, 418.0, 256.0, 26.0), "plan.energy", &["6 MV", "10 MV", "6 FFF"], 0);
    caption(&mut body, 424.0, 418.0, "Dose grid");
    caption(&mut body, 17.0, 450.0, "Technique");
    f.choice(&mut body, rect(139.0, 450.0, 256.0, 26.0), "plan.technique", &["VMAT 2 arcs", "Static fields"], 0);
    caption(&mut body, 424.0, 450.0, "Isocenter");
    for (row, keys, initial) in [
        (418.0, ["plan.grid.x", "plan.grid.y", "plan.grid.z"], [0.25; 3]),
        (450.0, ["plan.iso.x", "plan.iso.y", "plan.iso.z"], [0.4, -1.8, 12.6]),
    ] {
        for (index, key) in keys.into_iter().enumerate() {
            f.unit_number(
                &mut body,
                rect(546.0 + index as f32 * (256.0 + 5.0) / 3.0, row, (256.0 - 10.0) / 3.0, 26.0),
                key,
                initial[index],
                -1000.0,
                1000.0,
                if row == 418.0 { 2 } else { 1 },
                "",
                "cm",
            );
        }
    }

    ui::rule(&mut body, 498.0, 820.0, "CLINICAL GOALS");
    numeric_rows::goals(&mut body, rect(17.0, 513.0, 786.0, 218.0), &mut f);
    ui::rule(&mut body, 756.0, 820.0, "ROBUSTNESS AND IMAGING");
    for (x, title) in [(17.0, "SETUP UNCERTAINTY"), (424.0, "IMAGE GUIDANCE")] {
        ui::muted(&mut body, rect(x + 8.0, 774.0, 360.0, 18.0), title);
        body.seam(x, 790.0, 378.0, 1.0);
        body.seam(x, 932.0, 378.0, 1.0);
        body.seam(x, 790.0, 1.0, 143.0);
        body.seam(x + 377.0, 790.0, 1.0, 143.0);
    }

    f.check(&mut body, rect(29.0, 798.0, 354.0, 26.0), "plan.robust", "Use setup uncertainty", true);
    for (index, (caption_text, key)) in [
        ("Lateral", "plan.uncertainty.lateral"),
        ("Vertical", "plan.uncertainty.vertical"),
        ("Longitudinal", "plan.uncertainty.longitudinal"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 830.0 + index as f32 * 32.0;
        caption(&mut body, 29.0, y, caption_text);
        f.unit_number(&mut body, rect(171.0, y, 212.0, 26.0), key, 0.3, 0.0, 20.0, 2, "", "cm");
    }

    caption(&mut body, 436.0, 798.0, "Protocol");
    f.choice(&mut body, rect(558.0, 798.0, 232.0, 26.0), "plan.imaging", &["Daily image review", "At setup"], 0);
    caption(&mut body, 436.0, 830.0, "Match to");
    f.radios(&mut body, rect(558.0, 830.0, 232.0, 26.0), "plan.match", &["Bone", "Soft tissue"], 0);
    caption(&mut body, 436.0, 862.0, "Tolerance");
    f.unit_number(&mut body, rect(558.0, 862.0, 232.0, 26.0), "plan.tolerance", 0.2, 0.0, 20.0, 2, "", "cm");
    f.check(&mut body, rect(436.0, 894.0, 354.0, 26.0), "plan.review_match", "Review match before acceptance", true);
    ui::rule(&mut body, 944.0, 820.0, "NOTES");
    f.area(&mut body, rect(17.0, 964.0, 786.0, 42.0), "plan.notes", "Fictitious worksheet. Not clinical guidance.");
    ui::button(&mut body, rect(17.0, 1016.0, 150.0, 26.0), "Load template", actions, Command::Template(Group::Plan));
    ui::button(&mut body, rect(555.0, 1016.0, 110.0, 26.0), "Cancel", actions, Command::Revert(Group::Plan));
    ui::tone(&mut body, rect(677.0, 1016.0, 126.0, 26.0), "Save plan", ButtonTone::Primary, actions, Command::Apply(Group::Plan));
    body.finish();
    super::super::plan_tabs::mount(frame.tree, &pages, shared, actions, f.ui);
    frame.finish();
}
