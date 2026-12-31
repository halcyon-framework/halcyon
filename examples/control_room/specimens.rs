//! Application composition and value projection for stock, inert control previews.

#[cfg(test)]
pub(super) mod tests;

use super::{
    layout::{Fit, GridBuilder},
    model::{FieldKey, Model},
    ui::{self, Ui},
};
use halcyon::{
    core::{
        appearance::ButtonTone,
        composition::{mount, widget},
        icon::{IconId, IconSize},
        layout::{Alignment, FlexParams},
        math::RectF,
        theme::DensityMode,
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    model::selection_resolver::OptionId,
    widgets::{
        button::ButtonPresentation,
        control_preview::{
            BinaryPreview, ButtonPreview, ControlPreview, ListRowPreview, PreviewContent, PreviewState, SectionPreview, SegmentedPreview, SelectorPreview,
            SliderPreview, SpinBoxPreview, SpinPart, TabsPreview, TextPreview,
        },
        flex::Flex,
        list::{ListDecoration, ListItem},
        retained_slot::RetainedSlot,
        segmented_control::Segment,
        tab_bar::{TabEntries, TabEntry, TabId},
        tab_switcher::TabSwitcher,
        tabular_view::row::RowId,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Button,
    Primary,
    Destructive,
    Icons,
    Text,
    Number,
    Dropdown,
    Search,
    Slider,
    Segments,
    Check,
    Radio,
    Switch,
    Tabs,
    List,
    Section,
}

pub(super) fn selector(labels: &[&str], selected: usize) -> SelectorPreview {
    SelectorPreview::new(
        labels
            .iter()
            .enumerate()
            .map(|(index, label)| (OptionId::from_raw(index as u64), (*label).into()))
            .collect(),
        Some(OptionId::from_raw(selected as u64)),
    )
}

/// The example owns only content and ordinary retained projection.
pub(super) fn install(
    grid: &mut GridBuilder<'_>,
    bounds: RectF,
    fit: Fit,
    content: PreviewContent,
    state: PreviewState,
    density: Option<DensityMode>,
    ui: &mut Ui,
    project: impl Fn(&PreviewContent, &Model) -> Option<PreviewContent> + 'static,
) -> WidgetHandle<ControlPreview> {
    install_with(content, state, density, ui, project, |preview| grid.add(bounds, fit, preview))
}

pub(super) fn install_in(
    tree: &mut WidgetTree,
    parent: NodeId,
    content: PreviewContent,
    state: PreviewState,
    density: Option<DensityMode>,
    ui: &mut Ui,
    project: impl Fn(&PreviewContent, &Model) -> Option<PreviewContent> + 'static,
) -> WidgetHandle<ControlPreview> {
    install_with(content, state, density, ui, project, |preview| {
        mount(tree, parent, widget(preview).with_flex(FlexParams::new(1.0, 1.0, 26.0)).capture()).expect("ordinary inert comparison")
    })
}

fn install_with(
    content: PreviewContent,
    state: PreviewState,
    density: Option<DensityMode>,
    ui: &mut Ui,
    project: impl Fn(&PreviewContent, &Model) -> Option<PreviewContent> + 'static,
    install: impl FnOnce(ControlPreview) -> WidgetHandle<ControlPreview>,
) -> WidgetHandle<ControlPreview> {
    let mut preview = ControlPreview::new(content, state).expect("authored stock preview");
    preview.set_density(density);
    let handle = install(preview);
    let projected = handle.clone();
    ui.projections.push(Box::new(move |tree, model| {
        tree.update_widget(&projected, |preview, effects| {
            if let Some(next) = project(preview.content(), model) {
                if preview.set_content(next).expect("qualified preview projection") {
                    effects.invalidate_paint();
                }
            }
        })
        .expect("retained stock preview");
    }));

    handle
}

pub(super) fn text_projection(previous: &PreviewContent, next: &str) -> Option<PreviewContent> {
    let PreviewContent::Text(content) = previous else { return None };
    if content.text == next {
        return None;
    }
    let mut content = content.clone();
    content.text = next.to_owned();
    content.selection = content.selection.map(|_| 0..next.len());
    content.caret = content.caret.map(|_| next.len());

    Some(PreviewContent::Text(content))
}

pub(super) fn selector_projection(previous: &PreviewContent, selected: usize) -> Option<PreviewContent> {
    let PreviewContent::Selector(content) = previous else { return None };
    let id = content.items.get(selected).map(|(id, _)| *id);
    if content.current == id {
        return None;
    }
    let mut content = content.clone();
    content.current = id;

    Some(PreviewContent::Selector(content))
}

fn project(previous: &PreviewContent, model: &Model, kind: Kind, part: usize) -> Option<PreviewContent> {
    match kind {
        Kind::Text | Kind::Search => text_projection(previous, &model.fields[&FieldKey(if kind == Kind::Text { "anatomy.tag" } else { "anatomy.search" })].raw),
        Kind::Dropdown => selector_projection(previous, model.fields[&FieldKey("anatomy.mode")].value.choice()),
        Kind::Number => {
            let PreviewContent::SpinBox(content) = previous else { return None };
            let value = model.fields[&FieldKey("anatomy.speed")].value.number() as i64;
            if content.value == value {
                return None;
            }
            let mut content = content.clone();
            content.value = value;
            Some(PreviewContent::SpinBox(content))
        }
        Kind::Slider => {
            let position = (model.fields[&FieldKey("anatomy.slider")].value.number() / 100.0) as f32;
            (previous != &PreviewContent::Slider(SliderPreview::new(position))).then_some(PreviewContent::Slider(SliderPreview::new(position)))
        }
        Kind::Check | Kind::Switch | Kind::Radio => {
            let content = match previous {
                PreviewContent::Checkbox(value) | PreviewContent::Switch(value) | PreviewContent::Radio(value) => value,
                _ => return None,
            };
            let value = match kind {
                Kind::Check => model.fields[&FieldKey(if part == 0 { "anatomy.interlock.off" } else { "anatomy.interlock" })]
                    .value
                    .flag(),
                Kind::Switch => model.fields[&FieldKey(if part == 0 { "anatomy.sync.off" } else { "anatomy.sync" })]
                    .value
                    .flag(),
                _ => model.fields[&FieldKey("anatomy.remote")].value.choice() == part,
            };
            if content.value == value {
                return None;
            }
            let mut content = content.clone();
            content.value = value;
            Some(match kind {
                Kind::Check => PreviewContent::Checkbox(content),
                Kind::Switch => PreviewContent::Switch(content),
                _ => PreviewContent::Radio(content),
            })
        }
        Kind::Segments => {
            let PreviewContent::Segments(content) = previous else { return None };
            let selected = model.fields[&FieldKey("anatomy.segments")].value.choice();
            if content.selected == selected {
                return None;
            }
            let mut content = content.clone();
            content.selected = selected;
            content.active_part = Some(selected);
            Some(PreviewContent::Segments(content))
        }
        Kind::Tabs => {
            let PreviewContent::Tabs(content) = previous else { return None };
            let current = Some(TabId(model.fields[&FieldKey("anatomy.tabs")].value.choice() as u32 + 1));
            if content.current == current {
                return None;
            }
            let mut content = content.clone();
            content.current = current;
            content.active_part = current;
            Some(PreviewContent::Tabs(content))
        }
        Kind::List => {
            let PreviewContent::ListRow(content) = previous else { return None };
            let selected = model.selected_asset == 1;
            if content.selected == selected {
                return None;
            }
            let mut content = content.clone();
            content.selected = selected;
            Some(PreviewContent::ListRow(content))
        }
        Kind::Section => {
            let PreviewContent::Section(content) = previous else { return None };
            let expanded = model.fields[&FieldKey("anatomy.limits")].value.flag();
            if content.expanded == expanded {
                return None;
            }
            let mut content = content.clone();
            content.expanded = expanded;
            Some(PreviewContent::Section(content))
        }
        _ => None,
    }
}

pub(super) fn state(grid: &mut GridBuilder<'_>, bounds: RectF, kind: Kind, text: &str, state: PreviewState, ui: &mut Ui) {
    if kind == Kind::Icons {
        for (index, (icon, name)) in [
            (IconId::REFRESH, "Reset sample controls"),
            (IconId::FILTER, "Filter alarm points"),
            (IconId::PAUSE, "Pause live update"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut button = ButtonPreview::new(name);
            button.icon = Some((icon, IconSize::L));
            button.presentation = ButtonPresentation::Icon;
            install(
                grid,
                RectF::new(bounds.x + index as f32 * 32.0, bounds.y, 26.0, 26.0),
                Fit::Compact,
                PreviewContent::Button(button),
                state,
                None,
                ui,
                |_, _| None,
            );
        }
        return;
    }
    if matches!(kind, Kind::Check | Kind::Radio | Kind::Switch) {
        let parent = grid.reserve(bounds, Fit::Fill);
        let row = mount(grid.tree, parent, widget(Flex::row().with_spacing(0.0).with_align_items(Alignment::Center)).capture())
            .expect("independent preview composition");
        let root = grid.tree.resolve_widget(&row).expect("preview row");
        let mut spacing = None;
        ui.theme.push(Box::new(move |tree, theme, _| {
            let gap = match kind {
                Kind::Radio => theme.spacing.m,
                Kind::Check => 34.0 - theme.geometry.checkbox.size,
                _ => 6.0,
            };
            if spacing != Some(gap) {
                tree.update_widget(&row, |row, effects| {
                    row.set_spacing(gap);
                    effects.invalidate_layout();
                })
                .expect("preview composition spacing");
                spacing = Some(gap);
            }
        }));
        for part in 0..2 {
            let content = BinaryPreview::new(part == 1, (part == 1).then(|| text.to_owned()));
            let content = match kind {
                Kind::Check => PreviewContent::Checkbox(content),
                Kind::Radio => PreviewContent::Radio(content),
                _ => PreviewContent::Switch(content),
            };
            let preview = ControlPreview::new(content, state).expect("binary preview");
            let handle = mount(grid.tree, root, widget(preview).capture()).expect("preview member");
            ui.projections.push(Box::new(move |tree, model| {
                tree.update_widget(&handle, |preview, _| {
                    if let Some(content) = project(preview.content(), model, kind, part) {
                        preview.set_content(content).expect("binary projection");
                    }
                })
                .expect("retained binary preview");
            }));
        }
        return;
    }
    if kind == Kind::Slider {
        install(
            grid,
            RectF::new(bounds.x, bounds.y, 107.0, bounds.height),
            Fit::Fill,
            PreviewContent::Slider(SliderPreview::new(0.62)),
            state,
            None,
            ui,
            move |previous, model| project(previous, model, kind, 0),
        );
        let label = ui::label(grid, RectF::new(bounds.x + 113.0, bounds.y, 37.0, bounds.height), text);
        ui.dynamic(label, |model| format!("{:.0}%", model.fields[&FieldKey("anatomy.slider")].value.number()));
        return;
    }
    let content = match kind {
        Kind::Button | Kind::Primary | Kind::Destructive => {
            let mut content = ButtonPreview::new(text);
            content.tone = match kind {
                Kind::Primary => Some(ButtonTone::Primary),
                Kind::Destructive => Some(ButtonTone::Destructive),
                _ => None,
            };
            PreviewContent::Button(content)
        }
        Kind::Text | Kind::Search => {
            let mut content = TextPreview::new(text);
            if kind == Kind::Search {
                content.leading_icon = Some(IconId::SEARCH);
            }
            if kind == Kind::Text && state == PreviewState::Focus {
                content.selection = Some(0..text.len());
                content.caret = Some(text.len());
            }
            PreviewContent::Text(content)
        }
        Kind::Number => {
            let mut content = SpinBoxPreview::new(1450);
            content.min = Some(0);
            content.max = Some(3000);
            content.unit = Some("rpm".into());
            content.active_part = Some(SpinPart::Increment);
            PreviewContent::SpinBox(content)
        }
        Kind::Dropdown => PreviewContent::Selector(selector(&["Manual", "Auto", "Cascade"], 2)),
        Kind::Segments => {
            let mut content = SegmentedPreview::new(["Auto", "Man", "Off"].map(Segment::new).to_vec(), 0);
            content.active_part = Some(0);
            content.equal_width = true;
            content.fill_width = true;
            PreviewContent::Segments(content)
        }
        Kind::Tabs => {
            let tabs = TabEntries::try_new(vec![TabEntry::new(TabId(1), "Trends"), TabEntry::new(TabId(2), "Log")]).expect("authored tabs");
            let mut content = TabsPreview::new(tabs, Some(TabId(1)));
            content.active_part = Some(TabId(1));
            PreviewContent::Tabs(content)
        }
        Kind::List => {
            let mut item = ListItem::new(RowId::from_raw(1), text);
            item.leading = Some(ListDecoration::Icon(IconId::CHEVRON_RIGHT));
            PreviewContent::ListRow(ListRowPreview::new(item, bounds.height))
        }
        Kind::Section => {
            let mut content = SectionPreview::new(text, true);
            content.inline = true;
            PreviewContent::Section(content)
        }
        _ => unreachable!("independent compositions handled above"),
    };
    install(grid, bounds, Fit::Fill, content, state, None, ui, move |previous, model| project(previous, model, kind, 0));
}

/// Theme-owned density chooses an ordinary retained page; hidden controls have
/// no structural focus or input participation.
pub(super) fn density_pair(grid: &mut GridBuilder<'_>, bounds: RectF, density: DensityMode, ui: &mut Ui) -> [NodeId; 2] {
    let parent = grid.reserve(bounds, Fit::Density(density));
    density_pair_in(grid.tree, parent, density, ui, FlexParams::new(1.0, 1.0, 26.0))
}

pub(super) fn density_pair_in(tree: &mut WidgetTree, parent: NodeId, density: DensityMode, ui: &mut Ui, params: FlexParams) -> [NodeId; 2] {
    let active = std::rc::Rc::new(std::cell::Cell::new(0));
    let switcher = mount(tree, parent, widget(TabSwitcher::new(active.clone())).with_flex(params).capture()).expect("density pages");
    let root = tree.resolve_widget(&switcher).expect("density pages");
    let mut slots = Vec::new();
    let pages = std::array::from_fn(|index| {
        let selected = active.clone();
        let slot = mount(tree, root, widget(RetainedSlot::new().with_visibility(move || selected.get() == index)).capture()).expect("retained density page");
        let parent = tree.resolve_widget(&slot).expect("density page identity");
        slots.push(slot);
        let body = mount(tree, parent, widget(Flex::column().with_align_items(Alignment::Stretch)).capture()).expect("density page content");
        tree.resolve_widget(&body).expect("density body identity")
    });
    ui.theme.push(Box::new(move |tree, theme, _| {
        let next = usize::from(theme.density != density);
        if active.replace(next) != next {
            for slot in &slots {
                tree.update_widget(slot, |_, effects| effects.invalidate_layout()).expect("density visibility");
            }
            tree.update_widget(&switcher, |_, effects| effects.invalidate_layout())
                .expect("density page projection");
        }
    }));

    pages
}
