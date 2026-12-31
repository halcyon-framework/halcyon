//! Ordinary background rows and independently dismissible shared inline frames.

use super::*;
use halcyon::{
    core::{
        composition::{flex, inline_frame, mount as install, underlay, widget},
        icon::{IconId, IconSize},
        layout::{Alignment, EdgeInsets, FlexParams, Justification},
    },
    widgets::{
        button::{Button, ButtonPresentation},
        flex::Flex,
        label::{Label, LabelColorRole},
        retained_slot::RetainedSlot,
    },
};
use std::{cell::Cell, rc::Rc};

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let mut right = pane(grid, rect(1380.0, 0.0, 540.0, 1016.0), Surface::Well);
    let parent = right.reserve(rect(0.0, 0.0, 540.0, 1016.0), Fit::Fill);
    let (background, foreground) = install(
        right.tree,
        parent,
        underlay(
            widget(Flex::column().with_spacing(8.0).with_align_items(Alignment::Stretch).with_padding(EdgeInsets {
                left:   12.0,
                right:  12.0,
                top:    38.0,
                bottom: 0.0,
            }))
            .capture(),
            widget(Flex::column().with_align_items(Alignment::Stretch)).capture(),
        ),
    )
    .expect("ordinary confirmation underlay");
    let background = right.tree.resolve_widget(&background).expect("background rows");
    for (index, (caption, reading)) in [
        ("K-2101  Booster compressor", "1420 rpm"),
        ("K-2102  Export compressor", "1385 rpm"),
        ("P-2150A  Lube oil pump", "Run"),
        ("P-2150B  Standby pump", "Stby"),
    ]
    .into_iter()
    .cycle()
    .take(30)
    .enumerate()
    {
        let reading = if index == 0 || index == 2 { "" } else { reading };
        install(
            right.tree,
            background,
            flex(
                Flex::row().with_align_items(Alignment::Center),
                (
                    widget(Label::new(caption).with_size(12.0).with_color_role(LabelColorRole::Muted)).with_flex(FlexParams::new(1.0, 1.0, 1.0)),
                    widget(Label::new(reading).with_size(12.0).with_color_role(LabelColorRole::Muted)).with_flex(FlexParams::new(0.0, 0.0, 0.0)),
                ),
            )
            .with_flex(FlexParams::fixed(24.0)),
        )
        .expect("ordinary equipment background row");
    }

    let foreground = right.tree.resolve_widget(&foreground).expect("confirmation foreground");
    super::super::super::heading::mount_pane(right.tree, foreground, "Modal dialog", "Local sample only");
    let launch = install(
        right.tree,
        foreground,
        widget(Flex::column().with_spacing(38.0).with_align_items(Alignment::Stretch).with_padding(EdgeInsets {
            left:   24.0,
            right:  24.0,
            top:    8.0,
            bottom: 34.0,
        }))
        .with_flex(FlexParams::fixed(132.0))
        .capture(),
    )
    .expect("confirmation launches");
    let launch = right.tree.resolve_widget(&launch).expect("launch group");
    for (caption, kind) in [("Change setpoint", DialogKind::Setpoint), ("Trip pump", DialogKind::Trip)] {
        install(
            right.tree,
            launch,
            flex(
                Flex::row().with_justify_content(Justification::End),
                (widget(Button::with_text(caption).on_click(super::super::super::commands::click(actions, Command::Dialog(kind))))
                    .with_flex(FlexParams::fixed(172.0)),),
            )
            .with_flex(FlexParams::fixed(26.0)),
        )
        .expect("independent modal launch");
    }

    for (top, height, kind, title) in [
        (0.0, 440.0, DialogKind::Setpoint, "Change compressor setpoint"),
        (38.0, 244.0, DialogKind::Trip, "Trip pump P-2150A"),
    ] {
        let key = FieldKey(if kind == DialogKind::Setpoint { "preview.setpoint" } else { "preview.trip" });
        shared
            .lock()
            .expect("inline visibility")
            .register(key, Group::Session, Value::Flag(true), Rule::Flag);
        let visible = Rc::new(Cell::new(shared.lock().expect("inline visibility").fields[&key].value.flag()));
        let read = visible.clone();
        let host = install(
            right.tree,
            foreground,
            widget(Flex::column().with_align_items(Alignment::Stretch).with_padding(EdgeInsets {
                left: 24.0,
                right: 24.0,
                top,
                bottom: 0.0,
            }))
            .with_flex(FlexParams::fixed(top + height))
            .capture(),
        )
        .expect("reserved inline frame height");
        let host = right.tree.resolve_widget(&host).expect("inline frame reserve");
        let slot = install(right.tree, host, widget(RetainedSlot::new().with_visibility(move || read.get())).capture()).expect("inline visibility slot");
        let parent = right.tree.resolve_widget(&slot).expect("inline content");
        let close = Button::with_text(format!("Close {title}"))
            .try_with_icon(IconId::CLOSE, IconSize::L)
            .expect("registered close symbol")
            .try_with_presentation(ButtonPresentation::Icon)
            .expect("named close action")
            .on_click(super::super::super::commands::click(actions, Command::Value(key, Value::Flag(false))));
        let body = install(right.tree, parent, inline_frame(title, widget(Flex::column().with_align_items(Alignment::Stretch)).capture()).with_action(close))
            .expect("shared ordinary inline frame");
        let body = right.tree.resolve_widget(&body).expect("inline confirmation body");
        super::modal_content(right.tree, body, shared, actions, ui, kind, false);
        ui.projections.push(Box::new(move |tree, model| {
            let next = model.fields[&key].value.flag();
            if visible.replace(next) != next {
                tree.update_widget(&slot, |_, effects| effects.invalidate_layout()).expect("inline dismissal");
            }
        }));
    }
    right.finish();
}
