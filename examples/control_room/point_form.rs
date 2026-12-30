//! Sheet 04's application composition: ordinary fields in aligned point rows.
//! The ScrollArea, controls, capture and editing stay with their existing owners.

#[cfg(test)]
mod tests;

use super::{
    commands::{Actions, Command},
    data::{PointColumn, paint::Prepared},
    layout::{Fit, Grid, GridBuilder, Surface},
    model::{InspectorProperty, MODES, Model, Point, PointField, PointId, Shared},
    numeric::{self, Subject},
    presentation::{EndLabel, Tone},
    ui::{Ui, rect},
};
use halcyon::{
    core::{
        composition::{mount, remove_child, scroll_area, widget},
        layout::Alignment,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    widgets::{
        button::Button,
        checkbox::Checkbox,
        combo_box::ComboBox,
        flex::Flex,
        label::{Label, LabelColorRole},
        tabular_view::column::ColumnId,
    },
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

struct Row {
    root:     WidgetHandle<Grid>,
    ui:       Ui,
    displays: Vec<Display>,
    placed:   bool,
}

enum Display {
    Range(WidgetHandle<halcyon::widgets::linear_gauge::RangeIndicator>),
    Line(WidgetHandle<halcyon::widgets::sparkline::LineChart>),
}

pub(super) struct PointForm {
    body:          WidgetHandle<Flex>,
    header:        WidgetHandle<Grid>,
    rows:          BTreeMap<PointId, Row>,
    columns:       Vec<(ColumnId, PointColumn, Rc<Cell<bool>>)>,
    shared:        Shared,
    actions:       Actions,
    prepared:      Rc<RefCell<Prepared>>,
    configuration: u64,
    applied:       Option<(u64, u64)>,
    visible_rows:  Vec<PointId>,
}

impl PointForm {
    pub fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) -> Self {
        let columns: Vec<_> = PointColumn::ALL
            .iter()
            .enumerate()
            .map(|(i, (kind, _, _))| (ColumnId::from_raw(i as u64 + 1), *kind, Rc::new(Cell::new(true))))
            .collect();
        ui.columns = PointColumn::ALL
            .iter()
            .zip(&columns)
            .filter(|((kind, _, _), _)| !matches!(kind, PointColumn::Selected | PointColumn::Tag))
            .map(|((_, title, _), (id, _, _))| (*id, (*title).into()))
            .collect();
        let heading_parent = grid.reserve(rect(0.0, 66.0, 1540.0, 26.0), Fit::Fill);
        let mut header = GridBuilder::new(grid.tree, heading_parent, 1540.0, 26.0, Surface::Band);
        for (_, title, width) in PointColumn::ALL {
            header.add(rect(0.0, 0.0, width, 26.0), Fit::Fill, Label::new(title).with_size(12.0).with_color_role(LabelColorRole::Secondary));
        }

        let header = header.finish();
        // The reserved viewport owns both the common heading and one scroll owner.
        let viewport = grid.reserve(rect(0.0, 92.0, 1540.0, 332.0), Fit::Fill);
        let body = mount(grid.tree, viewport, scroll_area(widget(Flex::column().with_spacing(0.0).with_align_items(Alignment::Stretch)).capture()))
            .expect("ordinary point row viewport");
        let prepared = Rc::new(RefCell::new(Prepared::new(&shared.lock().expect("point presentation"))));
        let mut form = Self {
            body,
            header,
            rows: BTreeMap::new(),
            columns,
            shared: shared.clone(),
            actions: actions.clone(),
            prepared,
            configuration: 0,
            applied: None,
            visible_rows: Vec::new(),
        };
        let snapshot = shared.lock().expect("point row installation").clone();
        form.project(grid.tree, &snapshot);
        form
    }

    pub fn visible(&self, id: ColumnId) -> bool {
        self.columns.iter().any(|(key, _, visible)| *key == id && visible.get())
    }

    pub fn toggle(&mut self, id: ColumnId) -> bool {
        let Some((_, kind, visible)) = self.columns.iter_mut().find(|(key, _, _)| *key == id) else {
            return false;
        };
        if matches!(kind, PointColumn::Tag | PointColumn::Selected) {
            return false;
        }

        visible.set(!visible.get());
        self.configuration += 1;
        true
    }

    fn placements(&self) -> Vec<(f32, f32)> {
        let mut x = 0.0;
        self.columns
            .iter()
            .zip(PointColumn::ALL)
            .map(|((_, _, visible), (_, _, width))| {
                let width = if visible.get() { width } else { 0.0 };
                let result = (x, width);
                x += width;
                result
            })
            .collect()
    }

    pub fn choice_requests(&self, tree: &WidgetTree, model: &Model) -> Vec<super::ui::ChoiceRequest> {
        self.rows.values().flat_map(|row| row.ui.choice_requests(tree, model)).collect()
    }

    pub fn project_theme(&mut self, tree: &mut WidgetTree, theme: &halcyon::core::theme::Theme, model: &Model) {
        for row in self.rows.values_mut() {
            row.ui.project_theme(tree, theme, model);
        }
    }

    pub fn project(&mut self, tree: &mut WidgetTree, model: &Model) {
        let changed = self.prepared.borrow_mut().update(model);
        let removed: Vec<_> = self.rows.keys().filter(|id| model.point(**id).is_none()).copied().collect();
        for id in removed {
            let row = self.rows.remove(&id).expect("owned point row");
            remove_child(tree, &self.body, &row.root).expect("retire only the removed point row");
        }

        let parent = tree.resolve_widget(&self.body).expect("point list identity");
        for point in &model.points {
            if !self.rows.contains_key(&point.id) {
                let row = self.mount_row(tree, parent, point);
                self.rows.insert(point.id, row);
            }
        }

        for id in changed {
            if let Some(row) = self.rows.get(&PointId(id)) {
                for display in &row.displays {
                    match display {
                        Display::Range(handle) => {
                            let presentation = self.prepared.borrow().range(id).expect("current range").clone();
                            tree.update_widget(handle, |widget, effects| {
                                if widget.set_presentation(presentation) {
                                    effects.invalidate_paint();
                                }
                            })
                            .expect("retained stock range");
                        }
                        Display::Line(handle) => {
                            let presentation = self.prepared.borrow().line(id).expect("current history").clone();
                            tree.update_widget(handle, |widget, effects| {
                                if widget.set_presentation(presentation) {
                                    effects.invalidate_paint();
                                }
                            })
                            .expect("retained stock history");
                        }
                    }
                }
            }
        }

        let geometry = (model.data_revision, self.configuration);
        if self.applied != Some(geometry) {
            let placements = self.placements();
            let columns_changed = self.applied.map(|(_, config)| config) != Some(self.configuration);
            if columns_changed {
                tree.update_widget(&self.header, |header, effects| {
                    header.column_placements(&placements, 26.0);
                    effects.invalidate_layout();
                })
                .expect("shared point headings");
            }

            let visible = model.visible_points();
            let order_changed = self.visible_rows != visible;
            for (id, row) in &mut self.rows {
                tree.update_widget(&row.root, |grid, effects| {
                    let shown = visible.contains(id);
                    let selected = model.selected_point == Some(*id);
                    let visibility_changed = grid.visible != shown;
                    let changed = grid.visible != shown || grid.selected != selected;
                    grid.visible = shown;
                    grid.selected = selected;
                    grid.surface(if selected {
                        Surface::Selected
                    } else if visible.iter().position(|visible| visible == id).unwrap_or(0) % 2 == 0 {
                        Surface::TableRow
                    } else {
                        Surface::TableEven
                    });
                    if columns_changed || !row.placed {
                        grid.column_placements(&placements, 24.0);
                    }

                    if visibility_changed || columns_changed || !row.placed {
                        effects.invalidate_layout();
                    }

                    if changed || order_changed || columns_changed || !row.placed {
                        effects.invalidate_paint();
                    }
                })
                .expect("retained point row geometry");
                row.placed = true;
            }

            self.visible_rows = visible;
            self.applied = Some(geometry);
        }

        for row in self.rows.values_mut() {
            row.ui.project(tree, model);
        }
    }

    fn mount_row(&self, tree: &mut WidgetTree, parent: halcyon::core::widget_tree::NodeId, point: &Point) -> Row {
        let id = point.id;
        let mut grid = GridBuilder::new(tree, parent, 1540.0, 24.0, Surface::Pane);
        let mut ui = Ui::default();
        let mut displays = Vec::new();
        for (column, _, width) in PointColumn::ALL {
            let bounds = rect(0.0, 0.0, width, 24.0);
            let visible = self.columns.iter().find(|(_, kind, _)| *kind == column).expect("owned point column").2.clone();
            let slot = grid.add(bounds, Fit::Fill, super::layout::Slot::new().with_focus_visibility(move || visible.get()));
            let slot = grid.tree.resolve_widget(&slot).expect("point column visibility");
            let mut cell = GridBuilder::new(grid.tree, slot, width, 24.0, Surface::None);
            let grid = &mut cell;
            match column {
                PointColumn::Selected => {
                    let send = self.actions.clone();
                    let holder = grid.reserve(bounds, Fit::Fill);
                    let mut cell = GridBuilder::new(grid.tree, holder, 30.0, 24.0, Surface::None);
                    let check = cell.add(
                        rect(8.0, 0.0, 14.0, 24.0),
                        Fit::Fill,
                        Checkbox::checked(false).on_toggle_changed(move |checked| send(Command::SelectPoint(checked.then_some(id)))),
                    );
                    cell.finish();
                    ui.projections.push(Box::new(move |tree, model| {
                        tree.update_widget(&check, |check, effects| {
                            let next = model.selected_point == Some(id);
                            if check.is_checked() != next {
                                check.set_checked(next);
                                effects.invalidate_paint();
                            }
                        })
                        .expect("point selection check");
                    }));
                }

                PointColumn::Tag => {
                    let send = self.actions.clone();
                    grid.add(
                        bounds,
                        Fit::Fill,
                        Button::with_text(&point.tag)
                            .with_padding(0.0)
                            .with_toolbar_chrome(halcyon::core::appearance::ToolbarButtonTone::Neutral)
                            .on_click(move || send(Command::SelectPoint(Some(id)))),
                    );
                }

                PointColumn::Low | PointColumn::High | PointColumn::Setpoint => {
                    let field = match column {
                        PointColumn::Low => PointField::Low,
                        PointColumn::High => PointField::High,
                        _ => PointField::Setpoint,
                    };
                    numeric::mount(
                        grid,
                        bounds,
                        &self.shared,
                        &self.actions,
                        &mut ui,
                        Subject::Fixed(id),
                        InspectorProperty::Point(field),
                        id == PointId(11) && field == PointField::Low,
                    );
                }

                PointColumn::Mode => mount_mode(grid, bounds, id, &self.actions, &mut ui, point),
                PointColumn::Range => {
                    let presentation = self.prepared.borrow().range(id.0).expect("current row range").clone();
                    displays.push(Display::Range(grid.add(bounds, Fit::Fill, halcyon::widgets::linear_gauge::RangeIndicator::new(presentation))));
                }
                PointColumn::Trend => {
                    let presentation = self.prepared.borrow().line(id.0).expect("current row history").clone();
                    displays.push(Display::Line(grid.add(bounds, Fit::Fill, halcyon::widgets::sparkline::LineChart::new(presentation))));
                }

                PointColumn::Value => {
                    let label = grid.add(bounds, Fit::Fill, EndLabel::new(""));
                    ui.projections.push(Box::new(move |tree, model| {
                        let point = model.point(id).expect("live point value");
                        let text = if !point.available {
                            "—".into()
                        } else {
                            format!("{}{}", if point.alarm() { "▲ " } else { "" }, value_text(point))
                        };
                        tree.update_widget(&label, |label, effects| {
                            let warning = point.alarm();
                            if label.text != text || label.solid.is_some() != warning {
                                label.text = text;
                                label.solid = warning.then_some(Tone::Warning);
                                effects.invalidate_layout();
                            }
                        })
                        .expect("read-only live value");
                    }));
                }

                PointColumn::Unit => {
                    let slot = grid.reserve(bounds, Fit::Fill);
                    let mut cell = GridBuilder::new(grid.tree, slot, width, 24.0, Surface::None);
                    let label = cell.add(rect(8.0, 0.0, width - 8.0, 24.0), Fit::Fill, Label::new(point.unit).with_color_role(LabelColorRole::Secondary));
                    cell.finish();
                    ui.dynamic(label, move |model| model.point(id).map(|point| point.unit.into()).unwrap_or_default());
                }

                _ => {
                    let label = grid.add(bounds, Fit::Fill, Label::new(""));
                    ui.dynamic(label, move |model| {
                        let point = model.point(id).expect("live point caption");
                        match column {
                            PointColumn::Description => point.description.clone(),
                            PointColumn::Unit => point.unit.into(),
                            PointColumn::Io => format!("AI-{:02}.{:02}", (id.0 - 1) / 8 + 1, (id.0 - 1) % 8 + 1),
                            PointColumn::Updated => {
                                let t = model.telemetry.samples.back().expect("live time").seconds as u32;
                                format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
                            }

                            PointColumn::Quality => if !point.available {
                                "No data"
                            } else if point.alarm() {
                                if point.acknowledged { "Ack · high" } else { "High" }
                            } else {
                                "Good"
                            }
                            .into(),
                            _ => unreachable!("declared point caption"),
                        }
                    });
                }
            }

            cell.finish();
        }

        grid.seam(0.0, 23.0, 1540.0, 1.0);
        Row {
            root: grid.finish(),
            ui,
            displays,
            placed: false,
        }
    }
}

fn value_text(point: &Point) -> String {
    if point.unit == "°C" {
        format!("{:.1}", point.value)
    } else if point.unit == "m³/h" {
        format!("{:.1}", point.value)
    } else {
        format!("{:.2}", point.value)
    }
}

fn mount_mode(grid: &mut GridBuilder<'_>, bounds: halcyon::core::math::RectF, id: PointId, actions: &Actions, ui: &mut Ui, point: &Point) {
    use halcyon::model::{
        default_selection_resolver::DefaultSelectionResolver,
        selection_resolver::{CommittedValue, OptionId, ResolverHandle},
    };
    let mut combo = ComboBox::new(ResolverHandle::new(DefaultSelectionResolver::strict())).with_interaction_policy(super::ui::choice_policy());
    combo.set_options(
        &MODES
            .iter()
            .enumerate()
            .map(|(i, label)| (OptionId::from_raw(i as u64), *label))
            .collect::<Vec<_>>(),
    );
    combo.set_text_input_enabled(false);
    let selected = MODES.iter().position(|mode| *mode == point.mode()).expect("point mode");
    combo
        .set_display_selection(Some(OptionId::from_raw(selected as u64)), point.mode().into())
        .expect("offered point mode");
    let send = actions.clone();
    combo.set_on_committed(move |value| {
        if let CommittedValue::ExistingOption(option) = value {
            send(Command::PointMode(id, option.raw() as usize));
        }
    });
    let handle = grid.add(bounds, Fit::Fill, combo);
    ui.choices.push(Box::new(move |tree, model| {
        let caption = model.point(id).expect("live point mode").mode();
        (tree.read_widget(&handle, |combo| combo.input_text() != caption).expect("retained point choice")).then(|| {
            (
                handle.clone(),
                halcyon::engines::cell_source::ComboBoxCellEditorSpec {
                    current_value: caption.into(),
                    options:       MODES.iter().map(|value| ((*value).into(), (*value).into())).collect(),
                },
            )
        })
    }));
}
