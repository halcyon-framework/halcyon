//! Shared live values with three simultaneous, explicitly sized density comparisons.

use super::{
    super::{
        commands::{Actions, Command},
        layout::{Fit, GridBuilder, Surface},
        model::{Group, Shared},
        specimens,
        ui::{self, Fields, Ui, rect},
    },
    pane,
};
use halcyon::{
    core::{
        composition::{mount as install, widget},
        theme::{DensityMode, Theme},
    },
    widgets::{
        button::Button,
        control_preview::{PreviewContent, PreviewState, TextPreview},
        label::Label,
    },
};

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    grouping(grid, shared, actions, ui);
    measurements(grid, shared, actions, ui);
    nesting(grid, shared, actions, ui);
    densities(grid, shared, actions, ui);
    grid.seam(938.0, 0.0, 1.0, 628.0);
    grid.seam(1380.0, 0.0, 1.0, 628.0);
    grid.seam(0.0, 628.0, 1920.0, 1.0);
}

fn grouping(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let mut frame = pane(grid, rect(0.0, 0.0, 938.0, 628.0), Surface::Pane);
    ui::header(&mut frame, 0.0, 938.0, "Grouping", "One shared structure, three grouping roles");
    let mut group = frame.scrolling(rect(0.0, 30.0, 938.0, 302.0), 938.0, Surface::Pane).with_offset(0.0, -30.0);
    use halcyon::{
        core::layout::Padding,
        widgets::{
            form_row::{FormCaptionReserve, FormCaptionStyle},
            groupbox::GroupBox,
        },
    };
    let style = FormCaptionStyle::default();
    let reserve = FormCaptionReserve::new(["Setpoint", "Mode", "High", "Low"], style.clone()).expect("grouping captions");
    for (index, caption) in ["Header band", "Title and rule", "Thin frame"].iter().enumerate() {
        let x = 12.0 + index as f32 * 308.0;
        ui::muted(&mut group, rect(x, 40.0, 296.0, 24.0), *caption);
        let mut fields = Fields {
            shared,
            actions,
            ui,
            group: Group::Density,
        };
        if index == 2 {
            for (y, title, first) in [(95.0, "CONTROL", true), (191.0, "LIMITS", false)] {
                let parent = group.reserve(rect(632.0, y, 294.0, 81.0), Fit::FixedHeight);
                let frame = install(
                    group.tree,
                    parent,
                    widget(GroupBox::empty(title).with_edge_padding(Padding {
                        left:   12.0,
                        right:  12.0,
                        top:    0.0,
                        bottom: 3.0,
                    }))
                    .capture(),
                )
                .expect("ordinary thin frame");
                let parent = group.tree.resolve_widget(&frame).expect("thin frame content");
                let local = reserve.clone().with_spacing(0.0, 10.0).expect("framed caption spacing");
                let mut rows = ui::FormRows::reserved(group.tree, parent, local, style.clone(), 0.0);
                if first {
                    rows.number(&mut fields, "Setpoint", "density.setpoint", 58.5, 0.0, 100.0, 1, "", "");
                    rows.choice(&mut fields, "Mode", "density.mode", &["Automatic", "Manual"], 0);
                } else {
                    rows.number(&mut fields, "High", "density.high", 68.0, 0.0, 100.0, 1, "", "");
                    rows.number(&mut fields, "Low", "density.low", 38.0, 0.0, 100.0, 1, "", "");
                }
            }
            ui::muted(&mut group, rect(632.0, 286.0, 294.0, 24.0), "Unfilled outline · related settings");
            continue;
        }
        let parent = group.reserve(rect(x, 72.0, 296.0, 230.0), Fit::FixedHeight);
        let mut sample = GridBuilder::new(group.tree, parent, 296.0, 230.0, Surface::None);
        if index == 0 {
            ui::band(&mut sample, 0.0, 296.0, "CONTROL");
            ui::band(&mut sample, 120.0, 296.0, "LIMITS");
        } else {
            ui::rule(&mut sample, 0.0, 296.0, "CONTROL");
            ui::rule(&mut sample, 120.0, 296.0, "LIMITS");
        }
        {
            let mut rows = ui::FormRows::in_reserved(&mut sample, rect(0.0, 31.0, 296.0, 64.0), reserve.clone(), style.clone(), 12.0);
            rows.number(&mut fields, "Setpoint", "density.setpoint", 58.5, 0.0, 100.0, 1, "", "");
            rows.choice(&mut fields, "Mode", "density.mode", &["Automatic", "Manual"], 0);
        }
        {
            let mut rows = ui::FormRows::in_reserved(&mut sample, rect(0.0, 151.0, 296.0, 64.0), reserve.clone(), style.clone(), 12.0);
            rows.number(&mut fields, "High", "density.high", 68.0, 0.0, 100.0, 1, "", "");
            rows.number(&mut fields, "Low", "density.low", 38.0, 0.0, 100.0, 1, "", "");
        }
        sample.finish();
    }

    group.finish();
    let mut group = frame;
    ui::header(&mut group, 332.0, 938.0, "Depth", "Six neutral roles");
    for (index, (surface, caption)) in [
        (Surface::Workspace, "Workspace"),
        (Surface::Well, "Data well"),
        (Surface::Field, "Field"),
        (Surface::Pane, "Panel"),
        (Surface::Band, "Band"),
        (Surface::Button, "Button"),
    ]
    .into_iter()
    .enumerate()
    {
        if matches!(surface, Surface::Field) {
            group.add(rect(12.0, 374.0 + index as f32 * 36.0, 78.0, 28.0), Fit::Fill, halcyon::widgets::text_field::TextField::new());
        } else {
            let mut swatch = pane(&mut group, rect(12.0, 374.0 + index as f32 * 36.0, 78.0, 28.0), surface);
            swatch.seam(0.0, 0.0, 78.0, 1.0);
            swatch.finish();
        }

        let label = ui::muted(&mut group, rect(102.0, 374.0 + index as f32 * 36.0, 210.0, 28.0), caption);
        let mut previous = None;
        ui.theme.push(Box::new(move |tree, theme, _| {
            let color = surface.color(theme);
            if previous != Some(color) {
                let encode = |value| (halcyon::core::scene::linear_to_srgb(value) * 255.0).round().clamp(0.0, 255.0) as u8;
                let text = color.map_or_else(
                    || format!("{caption}  no fill"),
                    |color| format!("{caption}  #{:02x}{:02x}{:02x}", encode(color.r), encode(color.g), encode(color.b)),
                );
                tree.set_label_text(&label, text).expect("ordinary depth caption");
                previous = Some(color);
            }
        }));
    }

    let mut assembly = pane(&mut group, rect(428.0, 375.0, 499.0, 240.0), Surface::Workspace);
    ui::muted(&mut assembly, rect(12.0, 4.0, 475.0, 18.0), "WORKSPACE");
    let mut panel = pane(&mut assembly, rect(12.0, 28.0, 475.0, 200.0), Surface::Pane);
    ui::header(&mut panel, 0.0, 475.0, "Pressure controller", "");
    let mut plot = pane(&mut panel, rect(12.0, 42.0, 185.0, 146.0), Surface::Well);
    plot.add(
        rect(10.0, 4.0, 165.0, 36.0),
        Fit::Fill,
        halcyon::widgets::readout::ValueReadout::new("64.3", "bar")
            .expect("density readout text")
            .with_size(halcyon::widgets::readout::ValueReadoutSize::Intermediate),
    );
    let history = {
        let model = shared.lock().expect("depth plot sample");
        super::super::charts::presentation(&model, 1, 1800.0)
    };
    plot.add(rect(8.0, 52.0, 169.0, 80.0), Fit::Fill, halcyon::widgets::sparkline::LineChart::new(history));
    for y in [46.0, 86.0, 126.0] {
        plot.seam(8.0, y, 169.0, 1.0);
    }

    plot.finish();
    let mut controls = pane(&mut panel, rect(209.0, 42.0, 254.0, 146.0), Surface::Pane);
    ui::band(&mut controls, 0.0, 254.0, "CONTROL");
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Density,
    };
    {
        let mut rows = ui::FormRows::in_pane(&mut controls, rect(0.0, 31.0, 254.0, 64.0), &["Target", "Rate"]);
        rows.number(&mut fields, "Target", "density.target", 58.5, 0.0, 100.0, 1, "", "bar");
        rows.number(&mut fields, "Rate", "density.rate", 2.0, 0.1, 10.0, 1, "", "bar/min");
    }
    ui::tone(&mut controls, rect(124.0, 106.0, 118.0, 26.0), "Apply", halcyon::core::appearance::ButtonTone::Primary, actions, Command::Apply(Group::Density));
    controls.finish();
    panel.finish();
    assembly.finish();
    group.finish();
}

fn measurements(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use super::super::presentation::dimension;
    let mut panel = pane(grid, rect(938.0, 0.0, 442.0, 628.0), Surface::Pane);
    ui::header(&mut panel, 0.0, 442.0, "Spacing scale", "Logical pixels");
    for (index, (width, caption)) in [
        (2.0, "Joined parts"),
        (4.0, "Stacked label"),
        (6.0, "Row gap"),
        (8.0, "Toolbar gap"),
        (12.0, "Pane padding"),
        (16.0, "Form padding"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 12.0 + (index % 2) as f32 * 216.0;
        let y = 52.0 + (index / 2) as f32 * 28.0;
        dimension(&mut panel, rect(x, y + 3.0, width, 14.0), false);
        ui::muted(&mut panel, rect(x + 24.0, y, 184.0, 22.0), format!("{width:.0}  {caption}"));
    }

    let mut pump = pane(&mut panel, rect(12.0, 144.0, 340.0, 160.0), Surface::Pane);
    pump.frame();
    ui::header(&mut pump, 0.0, 340.0, "Pump P-2150A", "");
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Density,
    };
    {
        let mut rows = ui::FormRows::in_pane(&mut pump, rect(0.0, 39.0, 340.0, 64.0), &["Target", "Rate"]);
        rows.number(&mut fields, "Target", "density.target", 58.5, 0.0, 100.0, 1, "", "bar");
        rows.number(&mut fields, "Rate", "density.rate", 2.0, 0.1, 10.0, 1, "", "bar/min");
    }
    ui::tone(&mut pump, rect(210.0, 118.0, 118.0, 26.0), "Apply", halcyon::core::appearance::ButtonTone::Primary, actions, Command::Apply(Group::Density));
    pump.finish();

    for (bounds, vertical, label_bounds, text) in [
        (rect(360.0, 144.0, 8.0, 30.0), true, rect(376.0, 148.0, 54.0, 22.0), "30"),
        (rect(12.0, 178.0, 12.0, 6.0), false, rect(28.0, 168.0, 40.0, 18.0), "12"),
        (rect(124.0, 178.0, 10.0, 6.0), false, rect(108.0, 160.0, 42.0, 18.0), "10"),
        (rect(360.0, 186.0, 8.0, 26.0), true, rect(376.0, 188.0, 54.0, 22.0), "26"),
        (rect(360.0, 212.0, 8.0, 6.0), true, rect(376.0, 210.0, 54.0, 18.0), "6"),
    ] {
        dimension(&mut panel, bounds, vertical);
        ui::muted(&mut panel, label_bounds, text);
    }

    ui::muted(&mut panel, rect(12.0, 307.0, 418.0, 20.0), "10 label-to-control · shared parameter start");
    ui::header(&mut panel, 327.0, 442.0, "Fixed metrics", "Regular");
    use halcyon::widgets::readout::{ReadoutCell, ReadoutColumn, ReadoutTable, ValueDirection, ValuePresentation, ValueTone};
    let rows = [
        ("Pane header", "30", "0"),
        ("Section header", "24", "0"),
        ("Control", "26", "2"),
        ("Table row", "24", "0"),
        ("Form row pitch", "32", "—"),
        ("Label to control", "10", "—"),
        ("Tab strip", "28", "0"),
        ("Toolbar", "36", "0"),
        ("Action bar", "40", "0"),
        ("Seam", "1", "0"),
    ]
    .into_iter()
    .map(|(caption, size, radius)| {
        vec![
            ReadoutCell::plain(caption),
            ReadoutCell::reading(ValuePresentation::new(size, ValueDirection::None, ValueTone::Neutral)),
            ReadoutCell::reading(ValuePresentation::new(radius, ValueDirection::None, ValueTone::Neutral)),
        ]
    })
    .collect();
    panel.add(
        rect(12.0, 357.0, 418.0, 264.0),
        Fit::FixedHeight,
        ReadoutTable::new(
            vec![
                ReadoutColumn::new("Element", 246.0),
                ReadoutColumn::numeric("Size", 84.0),
                ReadoutColumn::numeric("Radius", 88.0),
            ],
            rows,
        )
        .with_density(DensityMode::Regular),
    );
    panel.finish();
}

fn nesting(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let mut panel = pane(grid, rect(1380.0, 0.0, 540.0, 628.0), Surface::Pane);
    ui::header(&mut panel, 0.0, 540.0, "Nesting", "");
    ui::label(&mut panel, rect(12.0, 44.0, 246.0, 26.0), "✓ Flat hierarchy");
    ui::label(&mut panel, rect(282.0, 44.0, 246.0, 26.0), "× Nested cards");
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Density,
    };

    let mut flat = pane(&mut panel, rect(12.0, 82.0, 246.0, 178.0), Surface::Pane);
    flat.frame();
    ui::header(&mut flat, 0.0, 246.0, "Ventilation", "");
    ui::rule(&mut flat, 34.0, 246.0, "CONTROL");
    {
        let mut rows = ui::FormRows::in_pane(&mut flat, rect(0.0, 53.0, 246.0, 64.0), &["FiO₂", "Rate", "PEEP"]);
        rows.number(&mut fields, "FiO₂", "nest.fio2", 40.0, 21.0, 100.0, 0, "", "%");
        rows.number(&mut fields, "Rate", "nest.rate", 16.0, 1.0, 60.0, 0, "", "/min");
    }
    ui::rule(&mut flat, 120.0, 246.0, "LIMITS");
    {
        let mut rows = ui::FormRows::in_pane(&mut flat, rect(0.0, 139.0, 246.0, 32.0), &["FiO₂", "Rate", "PEEP"]);
        rows.number(&mut fields, "PEEP", "nest.peep", 5.0, 0.0, 30.0, 1, "", "");
    }
    flat.finish();

    // This is the explicitly rejected comparative illustration, not app chrome.
    let mut rejected = pane(&mut panel, rect(282.0, 82.0, 246.0, 178.0), Surface::Workspace);
    rejected.frame();
    ui::muted(&mut rejected, rect(10.0, 4.0, 226.0, 22.0), "Ventilation");
    let mut control = pane(&mut rejected, rect(10.0, 30.0, 226.0, 138.0), Surface::Band);
    control.frame();
    ui::muted(&mut control, rect(10.0, 4.0, 206.0, 20.0), "Control");
    let mut inner = pane(&mut control, rect(12.0, 28.0, 202.0, 98.0), Surface::Pane);
    inner.frame();
    ui::muted(&mut inner, rect(10.0, 4.0, 182.0, 18.0), "Limits");
    {
        let mut rows = ui::FormRows::in_pane(&mut inner, rect(0.0, 25.0, 202.0, 32.0), &["FiO₂"]);
        rows.number(&mut fields, "FiO₂", "nest.fio2", 40.0, 21.0, 100.0, 0, "", "%");
    }
    ui::muted(&mut inner, rect(10.0, 62.0, 182.0, 22.0), "Rate 16 /min · PEEP 5.0");
    inner.finish();
    control.finish();
    rejected.finish();

    ui::header(&mut panel, 264.0, 540.0, "Docking", "");
    for (index, caption) in ["Tree", "Data", "Inspector"].into_iter().enumerate() {
        let mut sample = pane(&mut panel, rect(12.0 + index as f32 * 172.0, 294.0, 172.0, 64.0), if index == 1 { Surface::Well } else { Surface::Band });
        ui::label(&mut sample, rect(12.0, 18.0, 148.0, 26.0), caption);
        sample.seam(171.0, 0.0, 1.0, 64.0);
        sample.finish();
    }

    for (index, (title, explanation)) in [
        ("Dock, don't float", "Shared edges keep the working space continuous."),
        ("Two levels of grouping", "Use a band, then a rule; avoid another card."),
        ("One label column per pane", "Align parameter starts across related rows."),
        ("Indent only in trees", "Reserve depth for a real parent–child hierarchy."),
        ("Color carries meaning", "Neutral chrome; color identifies actual state and data."),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 380.0 + index as f32 * 44.0;
        ui::label(&mut panel, rect(12.0, y, 516.0, 18.0), format!("✓ {title}"));
        ui::muted(&mut panel, rect(32.0, y + 19.0, 496.0, 22.0), explanation);
    }

    panel.finish();
}

fn densities(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let mut bottom = pane(grid, rect(0.0, 628.0, 1920.0, 388.0), Surface::Pane);
    ui::header(&mut bottom, 0.0, 1920.0, "Density", "Same data · simultaneous comparisons");
    for (index, (density, caption, visible)) in [
        (DensityMode::Compact, "Compact", 8),
        (DensityMode::Regular, "Standard", 6),
        (DensityMode::Comfortable, "Relaxed", 4),
    ]
    .into_iter()
    .enumerate()
    {
        let x = index as f32 * 638.0;
        let mut sample = super::pane(&mut bottom, rect(x, 40.0, 638.0, 348.0), Surface::Pane);
        let theme = Theme::dark_with_density(density);
        let height = theme.geometry.text_field.height;
        let text_size = theme.typography.font_size;
        let control_y = if density == DensityMode::Compact { 63.0 } else { 67.0 };
        let table_y = [142.0, 167.0, 182.0][index];
        let mut outline = pane(&mut sample, rect(12.0, 51.0, 614.0, 284.0), Surface::None);
        outline.frame();
        outline.finish();
        sample.add(
            rect(12.0, 0.0, 330.0, 30.0),
            Fit::Fill,
            Button::with_text(caption)
                .with_inline_chrome()
                .on_click(super::super::commands::click(actions, Command::Density(density))),
        );
        ui::muted(
            &mut sample,
            rect(352.0, 0.0, 274.0, 30.0),
            format!(
                "{visible} rows visible · {height:.0} / {:.0} / {text_size:.0} / {:.0} / {:.0}",
                theme.list_geom.row_height, theme.spacing.s, theme.padding.m
            ),
        );
        let mut fields = Fields {
            shared,
            actions,
            ui,
            group: Group::Density,
        };
        {
            use halcyon::{
                core::layout::{Alignment, FlexParams},
                widgets::{flex::Flex, form_row::FormCaptionStyle, label::LabelColorRole},
            };
            let caption_style = FormCaptionStyle::default().with_size(text_size - 1.0).expect("density caption size");
            let parent = sample.reserve(rect(12.0, control_y - theme.spacing.s * 0.5, 614.0, 3.0 * (height + theme.spacing.s)), Fit::FixedHeight);
            let mut rows = ui::FormRows::styled(sample.tree, parent, &["Patient", "Profile", "Volume"], caption_style, 12.0)
                .with_row_height(height + theme.spacing.s, theme.spacing.s * 0.5);
            let patient = rows.flow("Patient");
            let patient_pair = specimens::density_pair_in(rows.tree, patient, density, fields.ui, FlexParams::new(1.0, 1.0, 26.0));
            fields.text_in(rows.tree, patient_pair[0], "density.patient", "ICU-0412 · Bed 7", true);
            specimens::install_in(
                rows.tree,
                patient_pair[1],
                PreviewContent::Text(TextPreview::new("ICU-0412 · Bed 7")),
                PreviewState::Rest,
                Some(density),
                fields.ui,
                |previous, model| specimens::text_projection(previous, &model.fields[&super::super::model::FieldKey("density.patient")].raw),
            );

            let profile = rows.add("Profile", widget(Flex::row().with_spacing(8.0).with_align_items(Alignment::Center)).capture());
            let profile = rows.tree.resolve_widget(&profile).expect("density profile body");
            let profile_pair = specimens::density_pair_in(rows.tree, profile, density, fields.ui, FlexParams::new(1.0, 1.0, 26.0));
            fields.choice_in(rows.tree, profile_pair[0], "density.profile", &["Post-op", "Observation", "Recovery"], 0);
            specimens::install_in(
                rows.tree,
                profile_pair[1],
                PreviewContent::Selector(specimens::selector(&["Post-op", "Observation", "Recovery"], 0)),
                PreviewState::Rest,
                Some(density),
                fields.ui,
                |previous, model| specimens::selector_projection(previous, model.fields[&super::super::model::FieldKey("density.profile")].value.choice()),
            );
            ui::put_control(
                rows.tree,
                profile,
                Label::new("+ 15 min").with_size(text_size - 1.0).with_color_role(LabelColorRole::Secondary),
                FlexParams::new(0.0, 0.0, 0.0),
            );

            let volume_key = super::super::model::FieldKey("density.volume");
            shared.lock().expect("density value").register(
                volume_key,
                Group::Density,
                super::super::model::Value::Number(6.0),
                super::super::model::Rule::Number {
                    min:      0.0,
                    max:      10.0,
                    decimals: 0,
                },
            );
            let volume = rows.add("Volume", widget(Flex::row().with_spacing(8.0).with_align_items(Alignment::Center)).capture());
            let volume = rows.tree.resolve_widget(&volume).expect("density volume body");
            let sender = actions.clone();
            let slider = ui::put_control(
                rows.tree,
                volume,
                halcyon::widgets::slider::Slider::new(0.0, 10.0)
                    .with_value(6.0)
                    .with_step(1.0)
                    .on_value_changed(move |value| sender(Command::Value(volume_key, super::super::model::Value::Number(value as f64)))),
                FlexParams::new(1.0, 1.0, 26.0),
            );
            fields.ui.projections.push(Box::new(move |tree, model| {
                tree.update_widget(&slider, |slider, effects| {
                    let value = model.fields[&volume_key].value.number() as f32;
                    if slider.value() != value {
                        slider.set_value(value);
                        effects.invalidate_paint();
                    }
                })
                .expect("shared density slider");
            }));
            let value_pair = specimens::density_pair_in(rows.tree, volume, density, fields.ui, FlexParams::new(0.0, 1.0, 80.0));
            fields.number_in(rows.tree, value_pair[0], "density.volume", 6.0, 0.0, 10.0, 0, "", "");
            let mut value = TextPreview::new("6");
            value.alignment = halcyon::core::paragraph::TextAlign::Right;
            specimens::install_in(
                rows.tree,
                value_pair[1],
                PreviewContent::Text(value),
                PreviewState::Rest,
                Some(density),
                fields.ui,
                move |previous, model| specimens::text_projection(previous, &model.fields[&volume_key].raw),
            );
            ui::put_control(
                rows.tree,
                volume,
                Label::new("of 10").with_size(text_size - 1.0).with_color_role(LabelColorRole::Secondary),
                FlexParams::new(0.0, 0.0, 0.0),
            );
        }
        let entries = [
            ("HR", "Heart rate", 72.0, "bpm", 50.0, 100.0),
            ("RR", "Respiratory rate", 22.0, "/min", 8.0, 20.0),
            ("SpO₂", "Oxygen saturation", 98.0, "%", 94.0, 100.0),
            ("ABP S", "Arterial systolic", 118.0, "mmHg", 90.0, 140.0),
            ("ABP D", "Arterial diastolic", 76.0, "mmHg", 50.0, 90.0),
            ("T1", "Temperature", 37.1, "°C", 36.0, 38.0),
            ("EtCO₂", "End-tidal CO₂", 38.0, "mmHg", 30.0, 45.0),
            ("CVP", "Central venous", 8.0, "mmHg", 2.0, 12.0),
        ];
        use halcyon::widgets::{
            list_view::cell_painter::{ValueDirection, ValuePresentation, ValueTone},
            readout::{ReadoutCell, ReadoutColumn, ReadoutTable},
        };
        let columns = [
            ("Param", 60.0),
            ("Description", 194.0),
            ("Value", 90.0),
            ("Unit", 90.0),
            ("Low", 90.0),
            ("High", 90.0),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (title, width))| {
            if [2, 4, 5].contains(&index) {
                ReadoutColumn::numeric(title, width)
            } else {
                ReadoutColumn::new(title, width)
            }
        })
        .collect();
        let rows = entries
            .into_iter()
            .take(visible)
            .enumerate()
            .map(|(index, (key, caption, value, unit, low, high))| {
                let ordinary = |value: f64| ReadoutCell::reading(ValuePresentation::new(value.to_string(), ValueDirection::None, ValueTone::Neutral));
                vec![
                    ReadoutCell::strong(key),
                    ReadoutCell::strong(caption),
                    if index == 1 {
                        ReadoutCell::reading(ValuePresentation::new(value.to_string(), ValueDirection::Above, ValueTone::Warning))
                    } else {
                        ordinary(value)
                    },
                    ReadoutCell::plain(unit),
                    ordinary(low),
                    ordinary(high),
                ]
            })
            .collect();
        sample.add(
            rect(12.0, table_y, 614.0, theme.list_geom.row_height * (visible + 1) as f32),
            Fit::FixedHeight,
            ReadoutTable::new(columns, rows).with_density(density),
        );

        sample.finish();
        bottom.seam(x + 637.0, 40.0, 1.0, 348.0);
    }

    bottom.finish();
}
