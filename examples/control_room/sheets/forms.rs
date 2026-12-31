//! Complete forms and two simultaneous ordinary-control dialog illustrations.

use super::{
    super::{
        commands::{Actions, Command, DialogKind},
        layout::{Fit, GridBuilder, Surface},
        model::{FieldKey, Group, Rule, Shared, Value},
        ui::{self, Fields, Ui, rect},
    },
    pane,
};
use halcyon::core::appearance::ButtonTone;

pub(crate) mod backdrop;
mod dialog;
mod numeric_rows;
mod plan;

#[cfg(test)]
pub(crate) use numeric_rows::assert_sheet03_numeric_rows;

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    grouped(grid, shared, actions, ui);
    plan::mount(grid, shared, actions, ui);
    backdrop::mount(grid, shared, actions, ui);
    grid.seam(560.0, 0.0, 1.0, 1016.0);
    grid.seam(1380.0, 0.0, 1.0, 1016.0);
}

fn grouped(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use halcyon::{
        core::{
            composition::{mount as install, scroll_area, widget},
            layout::{Alignment, FlexParams},
        },
        widgets::flex::Flex,
    };

    let mut frame = pane(grid, rect(0.0, 0.0, 560.0, 1016.0), Surface::Pane);
    ui::header(&mut frame, 0.0, 560.0, "Grouped form", "");
    let viewport = frame.reserve(rect(0.0, 30.0, 560.0, 946.0), Fit::Fill);
    let content = install(
        frame.tree,
        viewport,
        scroll_area(widget(Flex::column().with_spacing(0.0).with_align_items(Alignment::Stretch)).capture()).with_flex(FlexParams::flexible(1.0)),
    )
    .expect("ordinary grouped-form viewport");
    let parent = frame.tree.resolve_widget(&content).expect("form content");
    let mut bodies = Vec::new();
    for (key, title, expanded) in [
        ("section.id", "Identification", true),
        ("section.measure", "Measurement", true),
        ("section.control", "Control", true),
        ("section.alarms", "Alarm limits", true),
        ("section.history", "Historian", true),
        ("section.interlocks", "Interlocks", true),
        ("section.access", "Access rights", false),
        ("section.revisions", "Revision history", false),
    ] {
        bodies.push(super::super::fold::bind(frame.tree, parent, key, title, Group::Session, expanded, true, shared, actions, ui).expect("section content"));
    }

    const CAPTIONS: &[&str] = &[
        "Tag",
        "Description",
        "Area / train",
        "Input",
        "Range",
        "Filter",
        "Mode",
        "Target",
        "Tuning",
        "Fail action",
        "Output limits",
        "Sampling",
        "Retention",
        "Permissive",
    ];
    let mut f = Fields {
        shared,
        actions,
        ui,
        group: Group::Loop,
    };
    {
        let mut rows = ui::FormRows::padded(frame.tree, bodies[0], CAPTIONS, 5.0, 9.0);
        rows.text(&mut f, "Tag", "loop.tag", "PIC-2041", true);
        rows.text(&mut f, "Description", "loop.description", "K-2101 discharge pressure", true);
        let body = rows.flow("Area / train");
        f.text_in(rows.tree, body, "loop.area", "Unit 200 · Compression", true);
        f.choice_in(rows.tree, body, "loop.train", &["Train A", "Train B", "Train C"], 0);
    }
    {
        let mut rows = ui::FormRows::padded(frame.tree, bodies[1], CAPTIONS, 5.0, 9.0);
        rows.text(&mut f, "Input", "loop.input", "AI-04.12", true);
        let body = rows.flow("Range");
        f.number_in(rows.tree, body, "loop.range.low", 0.0, -100.0, 100.0, 1, "", "bar");
        f.number_in(rows.tree, body, "loop.range.high", 100.0, 0.0, 1000.0, 1, "", "bar");
        rows.slider(&mut f, "Filter", "loop.filter", 2.5, 0.0, 60.0, 1, "s");
    }
    {
        let mut rows = ui::FormRows::padded(frame.tree, bodies[2], CAPTIONS, 5.0, 9.0);
        rows.segments(&mut f, "Mode", "loop.mode", &["Manual", "Auto", "Cascade"], 1);
        rows.number(&mut f, "Target", "loop.target", 58.5, 0.0, 100.0, 1, "", "bar");
        let body = rows.flow("Tuning");
        for (key, caption, value) in [("loop.kp", "Kp", 1.5), ("loop.ti", "Ti", 144.0), ("loop.td", "Td", 0.0)] {
            f.number_in(rows.tree, body, key, value, 0.0, 1000.0, 1, caption, "");
        }
        let body = rows.flow("Output limits");
        f.number_in(rows.tree, body, "loop.output.low", 0.0, 0.0, 100.0, 1, "Lo", "%");
        f.number_in(rows.tree, body, "loop.output.high", 100.0, 0.0, 100.0, 1, "Hi", "%");
        f.check_in(rows.tree, body, "loop.clamp", "Clamp", true);
        f.radios_with("loop.fail", &["Close", "Open", "Hold"], 2, |control| rows.add("Fail action", widget(control).capture()));
    }
    {
        // One container for the existing ListView; its cells remain resident CMS roles.
        let mut pane = GridBuilder::new(frame.tree, bodies[3], 560.0, 169.0, Surface::Pane);
        numeric_rows::alarms(&mut pane, rect(12.0, 10.0, 536.0, 160.0), &mut f);
        pane.finish();
        let mut rows = ui::FormRows::new(frame.tree, bodies[3], CAPTIONS);
        rows.check(&mut f, "", "loop.suppress", "Suppress during start-up", true);
    }
    {
        let mut rows = ui::FormRows::padded(frame.tree, bodies[4], CAPTIONS, 8.0, 5.0);
        let body = rows.flow("Sampling");
        f.choice_in(rows.tree, body, "loop.sampling", &["On change", "Periodic"], 0);
        f.number_in(rows.tree, body, "loop.deadband", 0.1, 0.0, 10.0, 2, "", "bar");
        let body = rows.flow("Retention");
        f.choice_in(rows.tree, body, "loop.retention", &["5 years", "1 year", "90 days"], 0);
        f.check_in(rows.tree, body, "loop.replicate", "Replicate offsite", true);
    }
    {
        let mut rows = ui::FormRows::padded(frame.tree, bodies[5], CAPTIONS, 9.0, 7.0);
        rows.check(&mut f, "", "loop.trip.hh", "Trip on HH", true);
        rows.add("Permissive", widget(halcyon::widgets::label::Label::new("✓ Available · local simulation")));
    }
    {
        let mut rows = ui::FormRows::padded(frame.tree, bodies[6], &[], 8.0, 24.0).with_row_height(32.0, 4.0);
        rows.add("", widget(halcyon::widgets::label::Label::new("Operator 1 · local sample editor").with_size(12.0)));
        rows.add("", widget(halcyon::widgets::label::Label::new("Shift lead · local sample review").with_size(12.0)));
        let mut revisions = GridBuilder::new(frame.tree, bodies[7], 560.0, 180.0, Surface::Pane);
        super::super::data::mount_events(&mut revisions, rect(0.0, 0.0, 560.0, 180.0), shared);
        revisions.finish();
    }

    let footer = frame.reserve(rect(0.0, 976.0, 560.0, 40.0), Fit::Fill);
    let mut pane = GridBuilder::new(frame.tree, footer, 560.0, 40.0, Surface::Chrome);
    let pending = ui::muted(&mut pane, rect(12.0, 7.0, 250.0, 26.0), "");
    f.ui.dynamic(pending, |model| format!("{} pending changes", model.pending(Group::Loop)));
    ui::button(&mut pane, rect(314.0, 7.0, 104.0, 26.0), "Revert", actions, Command::Revert(Group::Loop));
    ui::tone(&mut pane, rect(430.0, 7.0, 118.0, 26.0), "Apply", ButtonTone::Primary, actions, Command::Apply(Group::Loop));
    pane.seam(0.0, 0.0, 560.0, 1.0);
    pane.finish();
    frame.finish();
}

pub(in super::super) fn modal_content(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    parent: halcyon::core::widget_tree::NodeId,
    shared: &Shared,
    actions: &Actions,
    ui: &mut Ui,
    kind: DialogKind,
    live: bool,
) {
    dialog::mount(tree, parent, shared, actions, ui, kind, live);
}
