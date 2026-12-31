//! Shared live values with three simultaneous, explicitly sized density comparisons.

use super::{
    super::{
        commands::{Actions, Command},
        layout::{Fit, GridBuilder, Surface},
        model::{Group, Shared},
        specimens,
        ui::{self, Fields, Ui, rect},
    },
    pane, row_caption,
};
use halcyon::{
    core::{
        composition::{group_box, mount as install, widget},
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
    let caption_width = group.caption_track(&["Setpoint", "Mode", "High", "Low"], ui::CAPTION_SIZE);
    for (index, caption) in ["Header band", "Title and rule", "Thin frame"].iter().enumerate() {
        let x = 12.0 + index as f32 * 308.0;
        ui::muted(&mut group, rect(x, 40.0, 296.0, 24.0), *caption);
        if index == 2 {
            for (y, title, first, second) in [(95.0, "CONTROL", true, false), (191.0, "LIMITS", false, true)] {
                let parent = group.reserve(rect(632.0, y, 294.0, 81.0), Fit::FixedHeight);
                let content = install(
                    group.tree,
                    parent,
                    group_box(title, widget(super::super::layout::Grid::new(274.0, 58.0, Surface::None)).capture()).with_padding(3.0),
                )
                .expect("independent thin frame");
                let mut sample = GridBuilder::from_handle(group.tree, content);
                sample.shared_caption_columns(&[(rect(0.0, 0.0, 274.0, 58.0), 130.0)], caption_width.clone());
                let mut fields = Fields {
                    shared,
                    actions,
                    ui,
                    group: Group::Density,
                };
                if first {
                    ui::caption(&mut sample, rect(0.0, 0.0, 120.0, 26.0), "Setpoint");
                    fields.number(&mut sample, rect(130.0, 0.0, 144.0, 26.0), "density.setpoint", 58.5, 0.0, 100.0, 1);
                    ui::caption(&mut sample, rect(0.0, 32.0, 120.0, 26.0), "Mode");
                    fields.choice(&mut sample, rect(130.0, 32.0, 144.0, 26.0), "density.mode", &["Automatic", "Manual"], 0);
                }

                if second {
                    ui::caption(&mut sample, rect(0.0, 0.0, 120.0, 26.0), "High");
                    fields.number(&mut sample, rect(130.0, 0.0, 144.0, 26.0), "density.high", 68.0, 0.0, 100.0, 1);
                    ui::caption(&mut sample, rect(0.0, 32.0, 120.0, 26.0), "Low");
                    fields.number(&mut sample, rect(130.0, 32.0, 144.0, 26.0), "density.low", 38.0, 0.0, 100.0, 1);
                }

                sample.finish();
            }

            ui::muted(&mut group, rect(632.0, 286.0, 294.0, 24.0), "Unfilled outline · related settings");
            continue;
        }

        let parent = group.reserve(rect(x, 72.0, 296.0, 230.0), Fit::Fill);
        let content = parent;
        let mut sample = GridBuilder::new(group.tree, content, 296.0, 230.0, Surface::None);
        sample.shared_caption_columns(&[(rect(12.0, 34.0, 272.0, 178.0), 142.0)], caption_width.clone());
        if index == 0 {
            ui::band(&mut sample, 0.0, 296.0, "CONTROL");
            ui::band(&mut sample, 120.0, 296.0, "LIMITS");
        } else if index == 1 {
            ui::rule(&mut sample, 0.0, 296.0, "CONTROL");
            ui::rule(&mut sample, 120.0, 296.0, "LIMITS");
        }

        let mut fields = Fields {
            shared,
            actions,
            ui,
            group: Group::Density,
        };
        row_caption(&mut sample, 34.0, "Setpoint");
        fields.number(&mut sample, rect(142.0, 34.0, 142.0, 26.0), "density.setpoint", 58.5, 0.0, 100.0, 1);
        row_caption(&mut sample, 66.0, "Mode");
        fields.choice(&mut sample, rect(142.0, 66.0, 142.0, 26.0), "density.mode", &["Automatic", "Manual"], 0);
        row_caption(&mut sample, 154.0, "High");
        fields.number(&mut sample, rect(142.0, 154.0, 142.0, 26.0), "density.high", 68.0, 0.0, 100.0, 1);
        row_caption(&mut sample, 186.0, "Low");
        fields.number(&mut sample, rect(142.0, 186.0, 142.0, 26.0), "density.low", 38.0, 0.0, 100.0, 1);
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
    ui::muted(&mut controls, rect(10.0, 34.0, 66.0, 26.0), "Target");
    fields.unit_number(&mut controls, rect(86.0, 34.0, 156.0, 26.0), "density.target", 58.5, 0.0, 100.0, 1, "", "bar");
    ui::muted(&mut controls, rect(10.0, 66.0, 66.0, 26.0), "Rate");
    fields.unit_number(&mut controls, rect(86.0, 66.0, 156.0, 26.0), "density.rate", 2.0, 0.1, 10.0, 1, "", "bar/min");
    ui::tone(&mut controls, rect(124.0, 106.0, 118.0, 26.0), "Apply", halcyon::core::appearance::ButtonTone::Primary, actions, Command::Apply(Group::Density));
    controls.finish();
    panel.finish();
    assembly.finish();
    group.finish();
}

fn measurements(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use super::super::presentation::Dimension;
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
        panel.add(rect(x, y + 3.0, width, 14.0), Fit::Fill, Dimension::new(false));
        ui::muted(&mut panel, rect(x + 24.0, y, 184.0, 22.0), format!("{width:.0}  {caption}"));
    }

    let mut pump = pane(&mut panel, rect(12.0, 144.0, 340.0, 160.0), Surface::Pane);
    pump.frame();
    ui::header(&mut pump, 0.0, 340.0, "Pump P-2150A", "");
    ui::muted(&mut pump, rect(12.0, 42.0, 100.0, 26.0), "Target");
    ui::muted(&mut pump, rect(12.0, 74.0, 100.0, 26.0), "Rate");
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Density,
    };
    fields.unit_number(&mut pump, rect(122.0, 42.0, 206.0, 26.0), "density.target", 58.5, 0.0, 100.0, 1, "", "bar");
    fields.unit_number(&mut pump, rect(122.0, 74.0, 206.0, 26.0), "density.rate", 2.0, 0.1, 10.0, 1, "", "bar/min");
    ui::tone(&mut pump, rect(210.0, 118.0, 118.0, 26.0), "Apply", halcyon::core::appearance::ButtonTone::Primary, actions, Command::Apply(Group::Density));
    pump.finish();

    for (bounds, vertical, label_bounds, text) in [
        (rect(360.0, 144.0, 8.0, 30.0), true, rect(376.0, 148.0, 54.0, 22.0), "30"),
        (rect(12.0, 178.0, 12.0, 6.0), false, rect(28.0, 168.0, 40.0, 18.0), "12"),
        (rect(124.0, 178.0, 10.0, 6.0), false, rect(108.0, 160.0, 42.0, 18.0), "10"),
        (rect(360.0, 186.0, 8.0, 26.0), true, rect(376.0, 188.0, 54.0, 22.0), "26"),
        (rect(360.0, 212.0, 8.0, 6.0), true, rect(376.0, 210.0, 54.0, 18.0), "6"),
    ] {
        panel.add(bounds, Fit::Fill, Dimension::new(vertical));
        ui::muted(&mut panel, label_bounds, text);
    }

    ui::muted(&mut panel, rect(12.0, 307.0, 418.0, 20.0), "10 label-to-control · shared parameter start");
    ui::header(&mut panel, 327.0, 442.0, "Fixed metrics", "Regular");
    ui::muted(&mut panel, rect(12.0, 357.0, 246.0, 24.0), "Element");
    ui::muted(&mut panel, rect(282.0, 357.0, 64.0, 24.0), "Size");
    ui::muted(&mut panel, rect(366.0, 357.0, 64.0, 24.0), "Radius");
    for (index, (caption, size, radius)) in [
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
    .enumerate()
    {
        let y = 381.0 + index as f32 * 24.0;
        ui::muted(&mut panel, rect(12.0, y, 246.0, 24.0), caption);
        ui::label(&mut panel, rect(282.0, y, 64.0, 24.0), size);
        ui::muted(&mut panel, rect(366.0, y, 64.0, 24.0), radius);
        panel.seam(12.0, y + 23.0, 418.0, 1.0);
    }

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
    ui::muted(&mut flat, rect(12.0, 56.0, 76.0, 26.0), "FiO₂");
    fields.unit_number(&mut flat, rect(98.0, 56.0, 136.0, 26.0), "nest.fio2", 40.0, 21.0, 100.0, 0, "", "%");
    ui::muted(&mut flat, rect(12.0, 88.0, 76.0, 26.0), "Rate");
    fields.unit_number(&mut flat, rect(98.0, 88.0, 136.0, 26.0), "nest.rate", 16.0, 1.0, 60.0, 0, "", "/min");
    ui::rule(&mut flat, 120.0, 246.0, "LIMITS");
    ui::muted(&mut flat, rect(12.0, 142.0, 76.0, 26.0), "PEEP");
    fields.unit_number(&mut flat, rect(98.0, 142.0, 136.0, 26.0), "nest.peep", 5.0, 0.0, 30.0, 1, "", "");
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
    ui::muted(&mut inner, rect(10.0, 28.0, 70.0, 26.0), "FiO₂");
    fields.unit_number(&mut inner, rect(84.0, 28.0, 106.0, 26.0), "nest.fio2", 40.0, 21.0, 100.0, 0, "", "%");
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
        let profile_y = control_y + height + theme.spacing.s;
        let volume_y = profile_y + height + theme.spacing.s;
        let table_y = [142.0, 167.0, 182.0][index];
        sample.caption_columns(&[(rect(24.0, control_y, 590.0, volume_y + height - control_y), 152.0)]);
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
        sample.add(rect(24.0, control_y, 118.0, height), Fit::Caption, Label::new("Patient").with_size(text_size - 1.0));
        let mut fields = Fields {
            shared,
            actions,
            ui,
            group: Group::Density,
        };
        let patient_pair = specimens::density_pair(&mut sample, rect(152.0, control_y, 462.0, height), density, fields.ui);
        let mut live_patient = GridBuilder::new(sample.tree, patient_pair[0], 462.0, height, Surface::None);
        fields.text(&mut live_patient, rect(0.0, 0.0, 462.0, height), "density.patient", "ICU-0412 · Bed 7", true);
        live_patient.finish();
        let mut patient = GridBuilder::new(sample.tree, patient_pair[1], 462.0, height, Surface::None);
        specimens::install(
            &mut patient,
            rect(0.0, 0.0, 462.0, height),
            Fit::Fill,
            PreviewContent::Text(TextPreview::new("ICU-0412 · Bed 7")),
            PreviewState::Rest,
            Some(density),
            fields.ui,
            |previous, model| specimens::text_projection(previous, &model.fields[&super::super::model::FieldKey("density.patient")].raw),
        );
        patient.finish();
        sample.add(rect(24.0, profile_y, 118.0, height), Fit::Caption, Label::new("Profile").with_size(text_size - 1.0));
        let profile_parts = sample.trailing_editor(rect(152.0, profile_y, 462.0, height), &[None], Label::new("+ 15 min").with_size(text_size - 1.0));
        let mut profile_region = GridBuilder::new(sample.tree, profile_parts[0], 280.0, height, Surface::None);
        let profile_pair = specimens::density_pair(&mut profile_region, rect(0.0, 0.0, 280.0, height), density, fields.ui);
        profile_region.finish();
        let mut live_profile = GridBuilder::new(sample.tree, profile_pair[0], 280.0, height, Surface::None);
        live_profile.fill_editor_width();
        fields.choice(&mut live_profile, rect(0.0, 0.0, 280.0, height), "density.profile", &["Post-op", "Observation", "Recovery"], 0);
        live_profile.finish();
        let mut comparison = GridBuilder::new(sample.tree, profile_pair[1], 280.0, height, Surface::None);
        comparison.fill_editor_width();
        specimens::install(
            &mut comparison,
            rect(0.0, 0.0, 280.0, height),
            Fit::Fill,
            PreviewContent::Selector(specimens::selector(&["Post-op", "Observation", "Recovery"], 0)),
            PreviewState::Rest,
            Some(density),
            fields.ui,
            |previous, model| specimens::selector_projection(previous, model.fields[&super::super::model::FieldKey("density.profile")].value.choice()),
        );
        comparison.finish();
        sample.add(rect(24.0, volume_y, 118.0, height), Fit::Caption, Label::new("Volume").with_size(text_size - 1.0));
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
        let sender = actions.clone();
        let volume_parts = sample.trailing_editor(rect(152.0, volume_y, 462.0, height), &[None, Some(80.0)], Label::new("of 10").with_size(text_size - 1.0));
        let mut slider_region = GridBuilder::new(sample.tree, volume_parts[0], 320.0, height, Surface::None);
        let slider = slider_region.add(
            rect(0.0, 0.0, 320.0, height),
            Fit::Density(density),
            halcyon::widgets::slider::Slider::new(0.0, 10.0)
                .with_value(6.0)
                .with_step(1.0)
                .on_value_changed(move |value| sender(Command::Value(volume_key, super::super::model::Value::Number(value as f64)))),
        );
        slider_region.finish();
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
        let mut value_region = GridBuilder::new(sample.tree, volume_parts[1], 80.0, height, Surface::None);
        let value_pair = specimens::density_pair(&mut value_region, rect(0.0, 0.0, 80.0, height), density, fields.ui);
        value_region.finish();
        let mut live_value = GridBuilder::new(sample.tree, value_pair[0], 80.0, height, Surface::None);
        fields.number(&mut live_value, rect(0.0, 0.0, 80.0, height), "density.volume", 6.0, 0.0, 10.0, 0);
        live_value.finish();
        let mut value = TextPreview::new("6");
        value.alignment = halcyon::core::paragraph::TextAlign::Right;
        let mut comparison = GridBuilder::new(sample.tree, value_pair[1], 80.0, height, Surface::None);
        specimens::install(
            &mut comparison,
            rect(0.0, 0.0, 80.0, height),
            Fit::Fill,
            PreviewContent::Text(value),
            PreviewState::Rest,
            Some(density),
            fields.ui,
            move |previous, model| specimens::text_projection(previous, &model.fields[&volume_key].raw),
        );
        comparison.finish();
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
