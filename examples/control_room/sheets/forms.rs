//! Complete forms and two simultaneous ordinary-control dialog illustrations.

use super::super::{
    commands::{Actions, Command, DialogKind},
    compose,
    model::{FieldKey, Group, Rule, Shared, Value},
    ui::{self, Fields, Ui},
};
use halcyon::{
    core::{
        appearance::ButtonTone,
        layout::Axis,
        widget_tree::{NodeId, WidgetTree},
    },
    widgets::flex::SurfaceRole,
};

pub(crate) mod backdrop;
mod dialog;
mod numeric_rows;
mod plan;

#[cfg(test)]
pub(crate) use numeric_rows::assert_sheet03_numeric_rows;

pub(super) fn mount(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use compose::panes::Divider;
    let (groups, rest) = ui
        .panes
        .split(tree, parent, Divider::FormsGrouped, Axis::Horizontal, (560.0, 1360.0), (320.0, 740.0));
    let (worksheet, dialogs) = ui
        .panes
        .split(tree, rest, Divider::FormsDialogs, Axis::Horizontal, (820.0, 540.0), (420.0, 320.0));
    grouped(tree, groups, shared, actions, ui);
    plan::mount(tree, worksheet, shared, actions, ui);
    backdrop::mount(tree, dialogs, shared, actions, ui);
}

fn grouped(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use halcyon::core::{composition::widget, layout::FlexParams};

    let frame = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    ui::header(tree, frame, "Grouped form", "");
    let parent = compose::scroll(
        tree,
        frame,
        FlexParams::new(1.0, 1.0, 1.0),
        halcyon::core::math::Size::new(420.0, 0.0),
        halcyon::widgets::flex::Flex::column().with_align_items(halcyon::core::layout::Alignment::Stretch),
    );
    let parent = compose::column(tree, parent, FlexParams::new(0.0, 0.0, 0.0), 0.0);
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
        bodies.push(super::super::fold::bind(tree, parent, key, title, Group::Session, expanded, true, shared, actions, ui).expect("section content"));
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
        let mut rows = ui::FormRows::padded(tree, bodies[0], CAPTIONS, 5.0, 9.0);
        rows.text(&mut f, "Tag", "loop.tag", "PIC-2041", true);
        rows.text(&mut f, "Description", "loop.description", "K-2101 discharge pressure", true);
        let body = rows.flow("Area / train");
        f.text_in(rows.tree, body, "loop.area", "Unit 200 · Compression", true);
        f.choice_in(rows.tree, body, "loop.train", &["Train A", "Train B", "Train C"], 0);
    }
    {
        let mut rows = ui::FormRows::padded(tree, bodies[1], CAPTIONS, 5.0, 9.0);
        rows.text(&mut f, "Input", "loop.input", "AI-04.12", true);
        let body = rows.flow("Range");
        f.number_in(rows.tree, body, "loop.range.low", 0.0, -100.0, 100.0, 1, "", "bar");
        f.number_in(rows.tree, body, "loop.range.high", 100.0, 0.0, 1000.0, 1, "", "bar");
        rows.slider(&mut f, "Filter", "loop.filter", 2.5, 0.0, 60.0, 1, "s");
    }
    {
        let mut rows = ui::FormRows::padded(tree, bodies[2], CAPTIONS, 5.0, 9.0);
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
        numeric_rows::alarms(tree, bodies[3], &mut f);
        let mut rows = ui::FormRows::new(tree, bodies[3], CAPTIONS);
        rows.check(&mut f, "", "loop.suppress", "Suppress during start-up", true);
    }
    {
        let mut rows = ui::FormRows::padded(tree, bodies[4], CAPTIONS, 8.0, 5.0);
        let body = rows.flow("Sampling");
        f.choice_in(rows.tree, body, "loop.sampling", &["On change", "Periodic"], 0);
        f.number_in(rows.tree, body, "loop.deadband", 0.1, 0.0, 10.0, 2, "", "bar");
        let body = rows.flow("Retention");
        f.choice_in(rows.tree, body, "loop.retention", &["5 years", "1 year", "90 days"], 0);
        f.check_in(rows.tree, body, "loop.replicate", "Replicate offsite", true);
    }
    {
        let mut rows = ui::FormRows::padded(tree, bodies[5], CAPTIONS, 9.0, 7.0);
        rows.check(&mut f, "", "loop.trip.hh", "Trip on HH", true);
        rows.add("Permissive", widget(halcyon::widgets::label::Label::new("✓ Available · local simulation")));
    }
    {
        let mut rows = ui::FormRows::padded(tree, bodies[6], &[], 8.0, 24.0).with_row_height(32.0, 4.0);
        rows.add("", widget(halcyon::widgets::label::Label::new("Operator 1 · local sample editor").with_size(12.0)));
        rows.add("", widget(halcyon::widgets::label::Label::new("Shift lead · local sample review").with_size(12.0)));
        let history = compose::column(tree, bodies[7], FlexParams::fixed(180.0), 0.0);
        super::super::data::mount_events(tree, history, shared);
    }

    let footer = compose::commands(tree, frame, 12.0);
    let pending = compose::put(tree, footer, halcyon::widgets::label::Label::new("").with_size(12.0), FlexParams::new(1.0, 1.0, 1.0));
    f.ui.dynamic(pending, |model| format!("{} pending changes", model.pending(Group::Loop)));
    ui::button(tree, footer, "Revert", actions, Command::Revert(Group::Loop));
    ui::tone(tree, footer, "Apply", ButtonTone::Primary, actions, Command::Apply(Group::Loop));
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
