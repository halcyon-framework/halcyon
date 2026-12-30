//! Complete forms and two simultaneous ordinary-control dialog illustrations.

use super::{
    super::{
        commands::{Actions, Command, DialogKind},
        layout::{Fit, GridBuilder, Surface},
        model::{FieldKey, Group, Rule, Shared, Value},
        ui::{self, Fields, Ui, rect},
    },
    pane, row_caption,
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
    let mut right = pane(grid, rect(1380.0, 0.0, 540.0, 1016.0), Surface::Well);
    ui::header(&mut right, 0.0, 540.0, "Modal dialog", "Local sample only");
    for (index, (caption, reading)) in [
        ("K-2101  Booster compressor", "1420 rpm"),
        ("K-2102  Export compressor", "1385 rpm"),
        ("P-2150A  Lube oil pump", "Run"),
        ("P-2150B  Standby pump", "Stby"),
    ]
    .iter()
    .cycle()
    .take(30)
    .enumerate()
    {
        let y = 38.0 + index as f32 * 32.0;
        let row = right.add(rect(12.0, y, 516.0, 24.0), Fit::Fill, backdrop::BackdropRow::new(caption, if index == 0 || index == 2 { "" } else { reading }));
        ui.projections.push(Box::new(move |tree, model| {
            // These are simultaneous local illustrations, not two modal stacks.
            // Clip only the portion beneath each face, preserving both margins.
            let obscured = [("preview.setpoint", 162.0, 602.0), ("preview.trip", 640.0, 884.0)]
                .into_iter()
                .any(|(key, top, bottom)| model.fields[&FieldKey(key)].value.flag() && y < bottom && y + 24.0 > top);
            tree.update_widget(&row, |row, effects| {
                if row.occluded != obscured {
                    row.occluded = obscured;
                    effects.invalidate_paint();
                }
            })
            .expect("illustrated equipment occlusion");
        }));
    }

    ui::button(&mut right, rect(344.0, 38.0, 172.0, 26.0), "Change setpoint", actions, Command::Dialog(DialogKind::Setpoint));
    ui::button(&mut right, rect(344.0, 102.0, 172.0, 26.0), "Trip pump", actions, Command::Dialog(DialogKind::Trip));
    for (y, height, kind, title) in [
        (162.0, 440.0, DialogKind::Setpoint, "Change compressor setpoint"),
        (640.0, 244.0, DialogKind::Trip, "Trip pump P-2150A"),
    ] {
        let key = FieldKey(if kind == DialogKind::Setpoint { "preview.setpoint" } else { "preview.trip" });
        shared
            .lock()
            .expect("dialog specimen visibility")
            .register(key, Group::Session, Value::Flag(true), Rule::Flag);
        let mut frame = pane(&mut right, rect(24.0, y, 492.0, height), Surface::Pane);
        frame.frame();
        let header = frame.reserve(rect(1.0, 1.0, 490.0, 30.0), Fit::Fill);
        let mut header = GridBuilder::new(frame.tree, header, 490.0, 30.0, Surface::Header);
        ui::header_with_button(
            &mut header,
            490.0,
            title,
            halcyon::widgets::button::Button::with_text("×").on_click(super::super::commands::click(actions, Command::Value(key, Value::Flag(false)))),
        );
        header.finish();
        let parent = frame.reserve(rect(12.0, 38.0, 468.0, height - 46.0), Fit::Fill);
        modal_content(frame.tree, parent, shared, actions, ui, kind, false);
        let frame = frame.finish();
        ui.projections.push(Box::new(move |tree, model| {
            let visible = model.fields[&key].value.flag();
            tree.update_widget(&frame, |frame, effects| {
                if frame.visible != visible {
                    frame.visible = visible;
                    effects.invalidate_layout();
                }
            })
            .expect("actual inline dialog dismissal");
        }));
    }

    right.finish();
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

    let caption_width = frame.caption_track(
        &[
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
        ],
        ui::CAPTION_SIZE,
    );
    let mut f = Fields {
        shared,
        actions,
        ui,
        group: Group::Loop,
    };
    {
        let mut pane = GridBuilder::new(frame.tree, bodies[0], 560.0, 110.0, Surface::Pane).with_offset(0.0, -54.0);
        pane.shared_caption_columns(&[(rect(12.0, 54.0, 536.0, 110.0), 142.0)], caption_width.clone());
        for (index, (caption, key, initial)) in [
            ("Tag", "loop.tag", "PIC-2041"),
            ("Description", "loop.description", "K-2101 discharge pressure"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 62.0 + index as f32 * 32.0;
            row_caption(&mut pane, y, caption);
            f.text(&mut pane, rect(142.0, y, 406.0, 26.0), key, initial, true);
        }

        row_caption(&mut pane, 126.0, "Area / train");
        f.text(&mut pane, rect(142.0, 126.0, 260.0, 26.0), "loop.area", "Unit 200 · Compression", true);
        f.choice(&mut pane, rect(410.0, 126.0, 138.0, 26.0), "loop.train", &["Train A", "Train B", "Train C"], 0);
        pane.finish();
    }

    {
        let mut pane = GridBuilder::new(frame.tree, bodies[1], 560.0, 110.0, Surface::Pane).with_offset(0.0, -188.0);
        pane.shared_caption_columns(&[(rect(12.0, 188.0, 536.0, 110.0), 142.0)], caption_width.clone());
        row_caption(&mut pane, 196.0, "Input");
        f.text(&mut pane, rect(142.0, 196.0, 406.0, 26.0), "loop.input", "AI-04.12", true);
        row_caption(&mut pane, 228.0, "Range");
        f.number(&mut pane, rect(142.0, 228.0, 150.0, 26.0), "loop.range.low", 0.0, -100.0, 100.0, 1);
        f.number(&mut pane, rect(308.0, 228.0, 150.0, 26.0), "loop.range.high", 100.0, 0.0, 1000.0, 1);
        ui::muted(&mut pane, rect(470.0, 228.0, 78.0, 26.0), "bar");
        row_caption(&mut pane, 260.0, "Filter");
        f.slider(&mut pane, rect(142.0, 260.0, 230.0, 26.0), "loop.filter", 2.5, 0.0, 60.0, 1);
        f.unit_number(&mut pane, rect(384.0, 260.0, 164.0, 26.0), "loop.filter", 2.5, 0.0, 60.0, 1, "", "s");
        pane.finish();
    }

    {
        let mut pane = GridBuilder::new(frame.tree, bodies[2], 560.0, 174.0, Surface::Pane).with_offset(0.0, -322.0);
        pane.shared_caption_columns(&[(rect(12.0, 322.0, 536.0, 174.0), 142.0)], caption_width.clone());
        row_caption(&mut pane, 330.0, "Mode");
        f.segments(&mut pane, rect(142.0, 330.0, 406.0, 26.0), "loop.mode", &["Manual", "Auto", "Cascade"], 1);
        row_caption(&mut pane, 362.0, "Target");
        f.number(&mut pane, rect(142.0, 362.0, 300.0, 26.0), "loop.target", 58.5, 0.0, 100.0, 1);
        ui::muted(&mut pane, rect(454.0, 362.0, 94.0, 26.0), "bar");
        row_caption(&mut pane, 394.0, "Tuning");
        for (index, (key, caption, value)) in [("loop.kp", "Kp", 1.5), ("loop.ti", "Ti", 144.0), ("loop.td", "Td", 0.0)]
            .into_iter()
            .enumerate()
        {
            let x = 142.0 + index as f32 * 136.0;
            ui::muted(&mut pane, rect(x, 394.0, 25.0, 26.0), caption);
            f.number(&mut pane, rect(x + 27.0, 394.0, 101.0, 26.0), key, value, 0.0, 1000.0, 1);
        }

        row_caption(&mut pane, 458.0, "Fail action");
        f.radios(&mut pane, rect(142.0, 458.0, 406.0, 26.0), "loop.fail", &["Close", "Open", "Hold"], 2);
        row_caption(&mut pane, 426.0, "Output limits");
        f.unit_number(&mut pane, rect(142.0, 426.0, 138.0, 26.0), "loop.output.low", 0.0, 0.0, 100.0, 1, "Lo", "%");
        f.unit_number(&mut pane, rect(288.0, 426.0, 138.0, 26.0), "loop.output.high", 100.0, 0.0, 100.0, 1, "Hi", "%");
        f.check(&mut pane, rect(434.0, 426.0, 114.0, 26.0), "loop.clamp", "Clamp", true);
        pane.finish();
    }

    {
        let mut pane = GridBuilder::new(frame.tree, bodies[3], 560.0, 201.0, Surface::Pane).with_offset(0.0, -520.0);
        numeric_rows::alarms(&mut pane, rect(12.0, 530.0, 536.0, 160.0), &mut f);
        f.check(&mut pane, rect(142.0, 692.0, 406.0, 26.0), "loop.suppress", "Suppress during start-up", true);
        pane.finish();
    }

    {
        let mut pane = GridBuilder::new(frame.tree, bodies[4], 560.0, 77.0, Surface::Pane).with_offset(0.0, -745.0);
        pane.shared_caption_columns(&[(rect(12.0, 745.0, 536.0, 77.0), 142.0)], caption_width.clone());
        row_caption(&mut pane, 756.0, "Sampling");
        f.choice(&mut pane, rect(142.0, 756.0, 190.0, 26.0), "loop.sampling", &["On change", "Periodic"], 0);
        f.number(&mut pane, rect(344.0, 756.0, 130.0, 26.0), "loop.deadband", 0.1, 0.0, 10.0, 2);
        ui::muted(&mut pane, rect(486.0, 756.0, 62.0, 26.0), "bar");
        row_caption(&mut pane, 788.0, "Retention");
        f.choice(&mut pane, rect(142.0, 788.0, 190.0, 26.0), "loop.retention", &["5 years", "1 year", "90 days"], 0);
        f.check(&mut pane, rect(344.0, 788.0, 204.0, 26.0), "loop.replicate", "Replicate offsite", true);
        pane.finish();
    }

    {
        let mut pane = GridBuilder::new(frame.tree, bodies[5], 560.0, 80.0, Surface::Pane).with_offset(0.0, -846.0);
        pane.shared_caption_columns(&[(rect(12.0, 846.0, 536.0, 80.0), 142.0)], caption_width.clone());
        f.check(&mut pane, rect(142.0, 858.0, 406.0, 26.0), "loop.trip.hh", "Trip on HH", true);
        row_caption(&mut pane, 890.0, "Permissive");
        ui::label(&mut pane, rect(142.0, 890.0, 406.0, 26.0), "✓ Available · local simulation");
        pane.finish();
    }

    {
        let mut access = GridBuilder::new(frame.tree, bodies[6], 560.0, 96.0, Surface::Pane);
        ui::muted(&mut access, rect(12.0, 12.0, 536.0, 24.0), "Operator 1 · local sample editor");
        ui::muted(&mut access, rect(12.0, 44.0, 536.0, 24.0), "Shift lead · local sample review");
        access.finish();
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
