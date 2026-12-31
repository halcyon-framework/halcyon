//! Responsive stock grouping, measured references and simultaneous density comparisons.
use super::super::{
    commands::{Actions, Command},
    compose,
    model::{Group, Shared},
    specimens,
    ui::{self, Fields, Ui},
};
use halcyon::{
    core::{
        composition::{group_box, mount as install, widget},
        layout::{Alignment, Axis, EdgeInsets, FlexParams},
        math::Size,
        theme::{DensityMode, Theme},
        widget_tree::{NodeId, WidgetTree},
    },
    widgets::{
        button::Button,
        container::Container,
        control_preview::{ButtonPreview, ControlPreview, PreviewContent, PreviewState, TextPreview},
        flex::{Flex, SurfaceEdge, SurfaceRole, SurfaceTreatment},
        form_row::{FormCaptionReserve, FormCaptionStyle},
        label::{Label, LabelColorRole},
        readout::{ReadoutCell, ReadoutColumn, ReadoutTable, ValueDirection, ValuePresentation, ValueTone},
    },
};

pub(super) fn mount(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use compose::panes::Divider;
    let (top, comparison) = ui
        .panes
        .split(tree, parent, Divider::DensityComparisons, Axis::Vertical, (628.0, 388.0), (440.0, 260.0));
    let (groups, rest) = ui
        .panes
        .split(tree, top, Divider::DensityGrouping, Axis::Horizontal, (938.0, 982.0), (420.0, 560.0));
    let (metrics, nested) = ui
        .panes
        .split(tree, rest, Divider::DensityMeasurements, Axis::Horizontal, (442.0, 540.0), (260.0, 300.0));
    grouping(tree, groups, shared, actions, ui);
    measurements(tree, metrics, shared, actions, ui);
    nesting(tree, nested, shared, actions, ui);
    densities(tree, comparison, shared, actions, ui);
}

fn grouping(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let frame = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    let (groups, depth) = ui
        .panes
        .split(tree, frame, compose::panes::Divider::GroupingDepth, Axis::Vertical, (332.0, 296.0), (240.0, 200.0));
    let frame = groups;
    ui::header(tree, frame, "Grouping", "One shared structure, three grouping roles");
    let group = compose::scroll(
        tree,
        frame,
        FlexParams::new(1.0, 1.0, 1.0),
        Size::new(780.0, 302.0),
        Flex::row()
            .with_spacing(12.0)
            .with_align_items(Alignment::Start)
            .with_padding(compose::inset(12.0, 10.0)),
    );
    let style = FormCaptionStyle::default();
    let reserve = FormCaptionReserve::new(["Setpoint", "Mode", "High", "Low"], style.clone()).expect("grouping captions");
    for (index, caption) in ["Header band", "Title and rule", "Thin frame"].into_iter().enumerate() {
        let sample = compose::column(tree, group, FlexParams::new(1.0, 1.0, 296.0), 12.0);
        ui::muted(tree, sample, caption);
        let mut fields = Fields {
            shared,
            actions,
            ui,
            group: Group::Density,
        };
        for (title, first) in [("CONTROL", true), ("LIMITS", false)] {
            let parent = if index == 2 {
                let body = install(tree, sample, group_box(title, widget(Flex::column().with_align_items(Alignment::Stretch)).capture()).with_padding(12.0))
                    .expect("ordinary thin grouping");
                tree.resolve_widget(&body).expect("framed group")
            } else {
                let body = compose::column(tree, sample, FlexParams::default(), 7.0);
                if index == 0 {
                    ui::band(tree, body, title);
                } else {
                    ui::rule(tree, body, title);
                }
                body
            };
            let mut rows = ui::FormRows::reserved(tree, parent, reserve.clone(), style.clone(), if index == 2 { 0.0 } else { 12.0 });
            if first {
                rows.number(&mut fields, "Setpoint", "density.setpoint", 58.5, 0.0, 100.0, 1, "", "");
                rows.choice(&mut fields, "Mode", "density.mode", &["Automatic", "Manual"], 0);
            } else {
                rows.number(&mut fields, "High", "density.high", 68.0, 0.0, 100.0, 1, "", "");
                rows.number(&mut fields, "Low", "density.low", 38.0, 0.0, 100.0, 1, "", "");
            }
        }
        ui::muted(
            tree,
            sample,
            if index == 0 {
                "Neutral band · related settings"
            } else if index == 1 {
                "Title and rule · related settings"
            } else {
                "Unfilled outline · related settings"
            },
        );
    }
    ui::header(tree, depth, "Depth", "Six neutral roles");
    let depth = compose::scroll(
        tree,
        depth,
        FlexParams::new(1.0, 1.0, 1.0),
        Size::new(780.0, 240.0),
        Flex::row()
            .with_spacing(12.0)
            .with_padding(compose::inset(12.0, 12.0))
            .with_align_items(Alignment::Stretch),
    );
    let swatches = compose::column(tree, depth, FlexParams::new(404.0, 1.0, 404.0), 8.0);
    for (index, caption) in ["Workspace", "Data well", "Field", "Panel", "Band", "Button"].into_iter().enumerate() {
        let line = compose::row(tree, swatches, FlexParams::fixed(28.0), 12.0);
        match index {
            2 => {
                compose::put(tree, line, halcyon::widgets::text_field::TextField::new(), FlexParams::fixed(78.0));
            }
            5 => {
                compose::put(
                    tree,
                    line,
                    ControlPreview::new(PreviewContent::Button(ButtonPreview::new("Button")), PreviewState::Rest).expect("stock face sample"),
                    FlexParams::fixed(78.0),
                );
            }
            _ => {
                let role = match index {
                    0 => SurfaceRole::Workspace,
                    1 => SurfaceRole::DataWell,
                    3 => SurfaceRole::WorkingSurface,
                    _ => SurfaceRole::SectionBand,
                };
                let well = compose::put(tree, line, Container::empty().with_height(28.0), FlexParams::fixed(78.0));
                let node = tree.resolve_widget(&well).expect("swatch extent");
                compose::put(tree, node, Flex::column().with_surface(SurfaceTreatment::new(role).with_seam(SurfaceEdge::Top)), FlexParams::default());
            }
        }
        let label = compose::put(tree, line, Label::new(caption).with_size(12.0).with_color_role(LabelColorRole::Secondary), FlexParams::new(1.0, 1.0, 1.0));
        let mut previous = None;
        ui.theme.push(Box::new(move |tree, theme, _| {
            let color = match index {
                0 => Some(theme.colors.surfaces.base0),
                1 => Some(theme.colors.surfaces.content),
                2 => theme.text_field_base_color(),
                3 => Some(theme.colors.surfaces.level1),
                4 => Some(theme.colors.surfaces.level2),
                _ => Some(theme.colors.controls.background),
            };
            if previous != Some(color) {
                let encode = |value| (halcyon::core::scene::linear_to_srgb(value) * 255.0).round().clamp(0.0, 255.0) as u8;
                let text =
                    color.map_or_else(|| format!("{caption}  no fill"), |c| format!("{caption}  #{:02x}{:02x}{:02x}", encode(c.r), encode(c.g), encode(c.b)));
                tree.set_label_text(&label, text).expect("ordinary depth caption");
                previous = Some(color);
            }
        }));
    }
    let assembly = compose::surface(tree, depth, FlexParams::new(498.0, 1.0, 498.0), SurfaceRole::Workspace, None);
    let assembly = compose::padded(tree, assembly, FlexParams::new(1.0, 1.0, 1.0), compose::inset(12.0, 4.0), 6.0);
    ui::muted(tree, assembly, "WORKSPACE");
    let panel = compose::surface(tree, assembly, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    ui::header(tree, panel, "Pressure controller", "");
    let body = compose::flow(
        tree,
        panel,
        Flex::row()
            .with_spacing(12.0)
            .with_padding(compose::inset(12.0, 12.0))
            .with_align_items(Alignment::Stretch),
        FlexParams::new(1.0, 1.0, 1.0),
    );
    let plot = compose::surface(tree, body, FlexParams::new(185.0, 1.0, 185.0), SurfaceRole::DataWell, None);
    let plot = compose::padded(tree, plot, FlexParams::new(1.0, 1.0, 1.0), compose::inset(10.0, 4.0), 12.0);
    compose::put(
        tree,
        plot,
        halcyon::widgets::readout::ValueReadout::new("64.3", "bar")
            .expect("density readout")
            .with_size(halcyon::widgets::readout::ValueReadoutSize::Intermediate),
        FlexParams::fixed(36.0),
    );
    let history = {
        let model = shared.lock().expect("depth plot sample");
        super::super::charts::presentation(&model, 1, 1800.0)
    };
    compose::put(tree, plot, halcyon::widgets::sparkline::LineChart::new(history), FlexParams::new(1.0, 1.0, 80.0));
    let controls = compose::column(tree, body, FlexParams::new(254.0, 1.0, 254.0), 0.0);
    ui::band(tree, controls, "CONTROL");
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Density,
    };
    {
        let mut rows = ui::FormRows::new(tree, controls, &["Target", "Rate"]);
        rows.number(&mut fields, "Target", "density.target", 58.5, 0.0, 100.0, 1, "", "bar");
        rows.number(&mut fields, "Rate", "density.rate", 2.0, 0.1, 10.0, 1, "", "bar/min");
    }
    let commands = compose::commands(tree, controls);
    ui::tone(tree, commands, "Apply", halcyon::core::appearance::ButtonTone::Primary, actions, Command::Apply(Group::Density));
}

fn measurements(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use super::super::presentation::dimension;
    let frame = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    ui::header(tree, frame, "Spacing scale", "Logical pixels");
    let panel = compose::body(tree, frame);
    let samples = [
        (2.0, "Joined parts"),
        (4.0, "Stacked label"),
        (6.0, "Row gap"),
        (8.0, "Toolbar gap"),
        (12.0, "Pane padding"),
        (16.0, "Form padding"),
    ];
    let scale = compose::padded(tree, panel, FlexParams::default(), compose::inset(12.0, 12.0), 6.0);
    for pair in samples.chunks(2) {
        let line = compose::row(tree, scale, FlexParams::fixed(22.0), 12.0);
        for &(span, caption) in pair {
            let item = compose::row(tree, line, FlexParams::new(1.0, 1.0, 1.0), 8.0);
            dimension(tree, item, span, 14.0, false);
            ui::muted(tree, item, format!("{span:.0}  {caption}"));
        }
    }
    let measured = compose::flow(
        tree,
        panel,
        Flex::row()
            .with_spacing(8.0)
            .with_padding(compose::inset(12.0, 4.0))
            .with_align_items(Alignment::Start),
        FlexParams::fixed(168.0),
    );
    let pump = compose::surface(tree, measured, FlexParams::new(1.0, 1.0, 340.0), SurfaceRole::WorkingSurface, None);
    ui::header(tree, pump, "Pump P-2150A", "");
    let content = compose::padded(
        tree,
        pump,
        FlexParams::default(),
        EdgeInsets {
            left:   0.0,
            right:  0.0,
            top:    9.0,
            bottom: 0.0,
        },
        0.0,
    );
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Density,
    };
    {
        let mut rows = ui::FormRows::new(tree, content, &["Target", "Rate"]);
        rows.number(&mut fields, "Target", "density.target", 58.5, 0.0, 100.0, 1, "", "bar");
        rows.number(&mut fields, "Rate", "density.rate", 2.0, 0.1, 10.0, 1, "", "bar/min");
    }
    let footer = compose::commands(tree, pump);
    ui::tone(tree, footer, "Apply", halcyon::core::appearance::ButtonTone::Primary, actions, Command::Apply(Group::Density));
    let ruler = compose::column(tree, measured, FlexParams::fixed(70.0), 0.0);
    let line = compose::row(tree, ruler, FlexParams::fixed(30.0), 8.0);
    dimension(tree, line, 30.0, 8.0, true);
    ui::muted(tree, line, "30");
    let content = compose::padded(
        tree,
        ruler,
        FlexParams::default(),
        EdgeInsets {
            left:   0.0,
            right:  0.0,
            top:    12.0,
            bottom: 0.0,
        },
        0.0,
    );
    let line = compose::row(tree, content, FlexParams::fixed(26.0), 8.0);
    dimension(tree, line, 26.0, 8.0, true);
    ui::muted(tree, line, "26");
    let line = compose::row(tree, content, FlexParams::fixed(6.0), 8.0);
    dimension(tree, line, 6.0, 8.0, true);
    ui::muted(tree, line, "6");
    let insets = compose::row(tree, panel, FlexParams::fixed(22.0), 12.0);
    for (span, label) in [(12.0, "12"), (10.0, "10")] {
        dimension(tree, insets, span, 6.0, false);
        ui::muted(tree, insets, label);
    }
    ui::muted(tree, panel, "10 label-to-control · shared parameter start");
    ui::header(tree, panel, "Fixed metrics", "Regular");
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
    compose::put(
        tree,
        panel,
        ReadoutTable::new(
            vec![
                ReadoutColumn::new("Element", 246.0),
                ReadoutColumn::numeric("Size", 84.0),
                ReadoutColumn::numeric("Radius", 88.0),
            ],
            rows,
        )
        .with_density(DensityMode::Regular),
        FlexParams::fixed(264.0),
    );
}

fn nesting(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let frame = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    ui::header(tree, frame, "Nesting", "");
    let panel = compose::body(tree, frame);
    let pair = compose::flow(
        tree,
        panel,
        Flex::row()
            .with_spacing(24.0)
            .with_padding(compose::inset(12.0, 10.0))
            .with_align_items(Alignment::Start),
        FlexParams::default(),
    );
    let flat = compose::column(tree, pair, FlexParams::new(1.0, 1.0, 246.0), 12.0);
    ui::label(tree, flat, "✓ Flat hierarchy");
    let content = install(tree, flat, group_box("", widget(Flex::column().with_align_items(Alignment::Stretch)).capture()).with_padding(0.0))
        .expect("ordinary flat frame");
    let content = tree.resolve_widget(&content).expect("flat content");
    ui::header(tree, content, "Ventilation", "");
    ui::rule(tree, content, "CONTROL");
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Density,
    };
    {
        let mut rows = ui::FormRows::new(tree, content, &["FiO₂", "Rate", "PEEP"]);
        rows.number(&mut fields, "FiO₂", "nest.fio2", 40.0, 21.0, 100.0, 0, "", "%");
        rows.number(&mut fields, "Rate", "nest.rate", 16.0, 1.0, 60.0, 0, "", "/min");
    }
    ui::rule(tree, content, "LIMITS");
    {
        let mut rows = ui::FormRows::new(tree, content, &["FiO₂", "Rate", "PEEP"]);
        rows.number(&mut fields, "PEEP", "nest.peep", 5.0, 0.0, 30.0, 1, "", "");
    }
    let rejected = compose::column(tree, pair, FlexParams::new(1.0, 1.0, 246.0), 12.0);
    ui::label(tree, rejected, "× Nested cards");
    let outer = install(tree, rejected, group_box("Ventilation", widget(Flex::column().with_align_items(Alignment::Stretch)).capture()).with_padding(10.0))
        .expect("comparative outer frame");
    let outer = tree.resolve_widget(&outer).expect("nested outer");
    let control = install(tree, outer, group_box("Control", widget(Flex::column().with_align_items(Alignment::Stretch)).capture()).with_padding(10.0))
        .expect("comparative control frame");
    let control = tree.resolve_widget(&control).expect("nested control");
    let inner = install(tree, control, group_box("Limits", widget(Flex::column().with_align_items(Alignment::Stretch)).capture()).with_padding(10.0))
        .expect("comparative limits frame");
    let inner = tree.resolve_widget(&inner).expect("nested limits");
    {
        let mut rows = ui::FormRows::new(tree, inner, &["FiO₂"]);
        rows.number(&mut fields, "FiO₂", "nest.fio2", 40.0, 21.0, 100.0, 0, "", "%");
    }
    ui::muted(tree, inner, "Rate 16 /min · PEEP 5.0");
    ui::header(tree, panel, "Docking", "");
    let dock = compose::flow(tree, panel, Flex::row().with_padding(compose::inset(12.0, 0.0)).with_align_items(Alignment::Stretch), FlexParams::fixed(64.0));
    for (index, caption) in ["Tree", "Data", "Inspector"].into_iter().enumerate() {
        let cell = compose::surface(
            tree,
            dock,
            FlexParams::new(1.0, 1.0, 1.0),
            if index == 1 { SurfaceRole::DataWell } else { SurfaceRole::SectionBand },
            (index != 2).then_some(SurfaceEdge::Right),
        );
        let content = compose::padded(tree, cell, FlexParams::new(1.0, 1.0, 1.0), compose::inset(12.0, 18.0), 0.0);
        ui::label(tree, content, caption);
    }
    let hints = compose::padded(tree, panel, FlexParams::default(), compose::inset(12.0, 12.0), 4.0);
    for (title, explanation) in [
        ("Dock, don't float", "Shared edges keep the working space continuous."),
        ("Two levels of grouping", "Use a band, then a rule; avoid another card."),
        ("One label column per pane", "Align parameter starts across related rows."),
        ("Indent only in trees", "Reserve depth for a real parent–child hierarchy."),
        ("Color carries meaning", "Neutral chrome; color identifies actual state and data."),
    ] {
        let item = compose::column(tree, hints, FlexParams::fixed(40.0), 1.0);
        ui::label(tree, item, format!("✓ {title}"));
        ui::muted(tree, item, explanation);
    }
}

fn densities(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let bottom = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    ui::header(tree, bottom, "Density", "Same data · simultaneous comparisons");
    let columns = compose::flow(tree, bottom, Flex::row().with_align_items(Alignment::Stretch), FlexParams::new(1.0, 1.0, 1.0));
    for (density, caption, visible) in [
        (DensityMode::Compact, "Compact", 8),
        (DensityMode::Regular, "Standard", 6),
        (DensityMode::Comfortable, "Relaxed", 4),
    ] {
        let outer = compose::surface(
            tree,
            columns,
            FlexParams::new(1.0, 1.0, 1.0),
            SurfaceRole::WorkingSurface,
            (density != DensityMode::Comfortable).then_some(SurfaceEdge::Right),
        );
        let sample = compose::body(tree, outer);
        let theme = Theme::dark_with_density(density);
        let height = theme.geometry.text_field.height;
        let text_size = theme.typography.font_size;
        let heading = compose::row(tree, sample, FlexParams::fixed(30.0), 8.0);
        compose::put(
            tree,
            heading,
            Button::with_text(caption)
                .with_inline_chrome()
                .on_click(super::super::commands::click(actions, Command::Density(density))),
            FlexParams::new(1.0, 1.0, 1.0),
        );
        ui::muted(
            tree,
            heading,
            format!(
                "{visible} rows visible · {height:.0} / {:.0} / {text_size:.0} / {:.0} / {:.0}",
                theme.list_geom.row_height, theme.spacing.s, theme.padding.m
            ),
        );
        let frame =
            install(tree, sample, group_box("", widget(Flex::column().with_spacing(12.0).with_align_items(Alignment::Stretch)).capture()).with_padding(12.0))
                .expect("ordinary density frame");
        let sample = tree.resolve_widget(&frame).expect("density frame content");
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
            let parent = sample;
            let mut rows = ui::FormRows::styled(tree, parent, &["Patient", "Profile", "Volume"], caption_style, 12.0)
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
                FlexParams::new(1.0, 1.0, 26.0),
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
                FlexParams::new(1.0, 1.0, 26.0),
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
                FlexParams::new(1.0, 1.0, 26.0),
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

        compose::put(
            tree,
            sample,
            ReadoutTable::new(columns, rows).with_density(density),
            FlexParams::fixed(theme.list_geom.row_height * (visible + 1) as f32),
        );
    }
}
