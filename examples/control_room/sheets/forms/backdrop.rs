//! Ordinary background rows and independently dismissible shared inline frames.

use super::*;
use halcyon::{
    core::{
        composition::{flex, inline_frame, mount as install, underlay, widget},
        icon::{IconId, IconSize},
        layout::{Alignment, EdgeInsets, FlexParams},
    },
    widgets::{
        button::{Button, ButtonPresentation},
        flex::Flex,
        label::{Label, LabelColorRole},
        retained_slot::RetainedSlot,
    },
};
use std::{cell::Cell, rc::Rc};

pub(super) fn mount(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let right = compose::surface(tree, parent, FlexParams::new(540.0, 1.0, 540.0), SurfaceRole::DataWell, None);
    let parent = compose::scroll(
        tree,
        right,
        FlexParams::new(1.0, 1.0, 1.0),
        halcyon::core::math::Size::new(540.0, 1016.0),
        Flex::column().with_align_items(Alignment::Stretch),
    );
    const EQUIPMENT: [(&str, &str, Option<(&str, DialogKind)>); 4] = [
        ("K-2101  Booster compressor", "1420 rpm", None),
        ("K-2102  Export compressor", "1385 rpm", Some(("Change setpoint", DialogKind::Setpoint))),
        ("P-2150A  Lube oil pump", "Run", Some(("Trip pump", DialogKind::Trip))),
        ("P-2150B  Standby pump", "Stby", None),
    ];
    super::super::super::heading::mount_pane(tree, parent, "Modal dialog", "Local sample only");
    let launch = install(
        tree,
        parent,
        widget(Flex::column().with_spacing(6.0).with_align_items(Alignment::Stretch).with_padding(EdgeInsets {
            left:   12.0,
            right:  12.0,
            top:    5.0,
            bottom: 5.0,
        }))
        .with_flex(FlexParams::fixed(132.0))
        .capture(),
    )
    .expect("equipment launch rows");
    let launch = tree.resolve_widget(&launch).expect("equipment launch group");
    for (caption, reading, action) in EQUIPMENT {
        let row = compose::flow(tree, launch, Flex::row().with_spacing(8.0).with_align_items(Alignment::Center), FlexParams::fixed(26.0));
        compose::put(tree, row, Label::new(caption).with_size(12.0).with_color_role(LabelColorRole::Muted), FlexParams::new(1.0, 1.0, 1.0));
        if let Some((caption, kind)) = action {
            compose::put(
                tree,
                row,
                Button::with_text(caption).on_click(super::super::super::commands::click(actions, Command::Dialog(kind))),
                FlexParams::fixed(172.0),
            );
        } else {
            compose::put(tree, row, Label::new(reading).with_size(12.0).with_color_role(LabelColorRole::Muted), FlexParams::new(0.0, 0.0, 0.0));
        }
    }
    let (background, foreground) = install(
        tree,
        parent,
        underlay(
            widget(Flex::column().with_spacing(8.0).with_align_items(Alignment::Stretch).with_padding(EdgeInsets {
                left:   12.0,
                right:  12.0,
                top:    0.0,
                bottom: 0.0,
            }))
            .capture(),
            widget(Flex::column().with_align_items(Alignment::Stretch)).capture(),
        )
        .with_flex(FlexParams::new(1.0, 1.0, 1.0)),
    )
    .expect("ordinary confirmation underlay");
    let background = tree.resolve_widget(&background).expect("background rows");
    for (caption, reading, _) in EQUIPMENT.into_iter().cycle().take(26) {
        install(
            tree,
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

    let foreground = tree.resolve_widget(&foreground).expect("confirmation foreground");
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
            tree,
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
        let host = tree.resolve_widget(&host).expect("inline frame reserve");
        let slot = install(tree, host, widget(RetainedSlot::new().with_visibility(move || read.get())).capture()).expect("inline visibility slot");
        let parent = tree.resolve_widget(&slot).expect("inline content");
        let close = Button::with_text(format!("Close {title}"))
            .try_with_icon(IconId::CLOSE, IconSize::L)
            .expect("registered close symbol")
            .try_with_presentation(ButtonPresentation::Icon)
            .expect("named close action")
            .on_click(super::super::super::commands::click(actions, Command::Value(key, Value::Flag(false))));
        let body = install(tree, parent, inline_frame(title, widget(Flex::column().with_align_items(Alignment::Stretch)).capture()).with_action(close))
            .expect("shared ordinary inline frame");
        let body = tree.resolve_widget(&body).expect("inline confirmation body");
        super::modal_content(tree, body, shared, actions, ui, kind, false);
        ui.projections.push(Box::new(move |tree, model| {
            let next = model.fields[&key].value.flag();
            if visible.replace(next) != next {
                tree.update_widget(&slot, |_, effects| effects.invalidate_layout()).expect("inline dismissal");
            }
        }));
    }
}
