//! Retained preview, hierarchy and placement controls using stock layout owners.

mod inspect;

use halcyon::{
    core::{
        appearance::{ProductAppearanceOwner, ProductSelectionFact, ToolbarButtonTone},
        composition::{Mount, build, child_handles, flex, insert_child, mount, remove_child, scroll_area, split_pane, toolbar, widget},
        layout::{Alignment, Axis, EdgeInsets, FlexParams},
        paragraph::TextAlign,
    },
    model::selection_resolver::{CommittedValue, OptionId},
    prelude::{Button, Flex, Label, ScreenFrameContext, TextField, WidgetHandle, WidgetTree},
    widgets::{
        auxiliary_text::AuxiliaryText,
        combo_box::ComboBox,
        section_header::SectionHeader,
        text_area::TextArea,
        toolbar::{Toolbar, ToolbarAppearance, ToolbarOverflow},
    },
};
use halcyon_wireframe::{Slot, WidgetKind, document::ROOT};

use super::{
    Action, Emitter, Gap, Inbox, Target, Token, callback,
    drag::{DropZone, Grip},
    workspace::Workspace,
};
use crate::storage::Template;
pub(super) use inspect::{Inspector, inspector};

pub(super) struct Chrome {
    pub hierarchy: WidgetHandle<Flex>,
    pub preview:   WidgetHandle<Flex>,
    pub placement: WidgetHandle<Flex>,
    pub inspector: WidgetHandle<Flex>,
    pub path:      WidgetHandle<TextField>,
    pub status:    WidgetHandle<Label>,
}

fn column() -> Flex {
    Flex::column().with_spacing(9.0).with_align_items(Alignment::Stretch)
}

fn row() -> Flex {
    Flex::row().with_spacing(7.0).with_align_items(Alignment::Center)
}

fn small_button(title: &str, sender: &Emitter, action: Action) -> Button {
    Button::with_text(title).on_click(callback(sender, action))
}

pub(super) fn mount_root(cx: &mut ScreenFrameContext<'_>) -> Result<WidgetHandle<Flex>, halcyon::core::composition::MountError> {
    cx.mount(widget(column().with_padding(EdgeInsets::all(14.0))).capture())
}

impl Chrome {
    pub fn mount(tree: &mut WidgetTree, root: &WidgetHandle<Flex>, sender: &Emitter) -> Result<Self, String> {
        let root = tree.resolve_widget(root).map_err(|error| error.to_string())?;
        let toolbar = toolbar(
            Toolbar::new()
                .with_overflow(ToolbarOverflow::Wrap)
                .with_padding(EdgeInsets::zero())
                .with_appearance(ToolbarAppearance::Transparent)
                .with_attached_edge(None),
            (
                widget(SectionHeader::new("Wireframe")),
                widget(small_button("Blank", sender, Action::Template(Template::Blank))),
                widget(small_button("Settings", sender, Action::Template(Template::Settings))),
                widget(small_button("Dashboard", sender, Action::Template(Template::Dashboard))),
                widget(small_button("Undo", sender, Action::Undo)),
                widget(small_button("Redo", sender, Action::Redo)),
            ),
        );
        mount(tree, root, toolbar).map_err(|error| error.to_string())?;

        let tree_area = flex(
            column(),
            (
                widget(SectionHeader::new("Design tree")),
                widget(AuxiliaryText::new("Select a row or use its Drag grip.")),
                scroll_area(widget(column()).capture()).with_flex(FlexParams::flexible(1.0)),
            ),
        );
        let preview_area = flex(
            column(),
            (
                widget(SectionHeader::new("Live preview")),
                widget(AuxiliaryText::new("Try controls here. Save keeps authored values.")),
                scroll_area(widget(column().with_padding(EdgeInsets::all(10.0))).capture()).with_flex(FlexParams::flexible(1.0)),
            ),
        );
        let inspector_area = flex(
            column(),
            (
                widget(SectionHeader::new("Inspector")),
                scroll_area(flex(column().with_padding(EdgeInsets::all(4.0)), (widget(column()).capture(), widget(column()).capture())))
                    .with_flex(FlexParams::flexible(1.0)),
            ),
        );
        let workspace = split_pane(
            Axis::Horizontal,
            tree_area,
            split_pane(Axis::Horizontal, preview_area, inspector_area)
                .initial_ratio(0.61)
                .leading_min(270.0)
                .trailing_min(252.0),
        )
        .initial_ratio(0.21)
        .leading_min(190.0)
        .trailing_min(522.0)
        .with_flex(FlexParams::flexible(1.0));
        let (((), (), hierarchy), (((), (), preview), ((), (placement, inspector)))) = mount(tree, root, workspace).map_err(|error| error.to_string())?;

        let (_, path, _) = mount(
            tree,
            root,
            flex(
                row(),
                (
                    widget(Label::new("Save path")),
                    widget(TextField::new().with_placeholder("New file path, e.g. my-design.json").with_max_len(Some(4096)))
                        .capture()
                        .with_flex(FlexParams::flexible(1.0)),
                    widget(small_button("Save copy", sender, Action::Save)),
                ),
            ),
        )
        .map_err(|error| error.to_string())?;
        let status = mount(tree, root, widget(Label::new("Starting Wireframe")).capture()).map_err(|error| error.to_string())?;

        Ok(Self {
            hierarchy,
            preview,
            placement,
            inspector,
            path,
            status,
        })
    }
}

/// A panel is application chrome. Its content can be replaced without affecting
/// the mounted preview, other panes or the owner of the command queue.
fn panel<R: Mount>(tree: &mut WidgetTree, parent: &WidgetHandle<Flex>, recipe: R) -> Result<R::Output, String> {
    let old = child_handles(tree, parent).map_err(|error| error.to_string())?;
    if old.len() > 1 {
        return Err("The editor panel no longer owns its original content".into());
    }
    let (fresh, output) = insert_child(tree, parent, 0, recipe).map_err(|error| error.to_string())?;
    if let Some(old) = old.first() {
        if let Err(error) = remove_child(tree, parent, old) {
            remove_child(tree, parent, &fresh).expect("a fresh editor panel can be retired");
            return Err(error.to_string());
        }
    }

    Ok(output)
}

pub(super) fn hierarchy(tree: &mut WidgetTree, parent: &WidgetHandle<Flex>, model: &Workspace, sender: &Emitter) -> Result<(), String> {
    const HIERARCHY_APPEARANCE: ProductAppearanceOwner = ProductAppearanceOwner(1);
    let entries = model.live.design().hierarchy();
    panel(
        tree,
        parent,
        flex(
            column().with_spacing(3.0),
            build(|scope| {
                for entry in entries {
                    let selected = entry.key == model.selected;
                    let current = if selected { "● " } else { "" };
                    let inset = 7.0 * entry.depth.min(7) as f32;
                    let slot = entry.location.as_ref().map(|location| location.slot.as_str());
                    let suffix = slot
                        .filter(|slot| *slot != halcyon_wireframe::document::CONTENT)
                        .map_or(String::new(), |slot| format!(" · {slot}"));
                    let title = format!("{current}{}{suffix}", entry.key);
                    let mut button = small_button(
                        &title,
                        sender,
                        Action::Select {
                            key:   entry.key.clone(),
                            stamp: model.stamp,
                        },
                    )
                    .with_caption_alignment(TextAlign::Left);
                    button.set_toolbar_chrome(
                        ToolbarButtonTone::Neutral,
                        Some(ProductSelectionFact {
                            owner: HIERARCHY_APPEARANCE,
                            selected,
                        }),
                    );
                    scope.mount(flex(
                        row().with_spacing(4.0).with_padding(EdgeInsets::new(0.0, 0.0, 0.0, inset)),
                        build(|scope| {
                            scope.mount(widget(button).with_flex(FlexParams::flexible(1.0)))?;
                            if entry.key.as_str() != ROOT {
                                scope.mount(
                                    widget(Grip::new(Token {
                                        key:   entry.key,
                                        stamp: model.stamp,
                                    }))
                                    .with_flex(FlexParams {
                                        shrink: 0.0,
                                        ..FlexParams::default()
                                    }),
                                )?;
                            }
                            Ok(())
                        }),
                    ))?;
                }
                Ok(())
            }),
        ),
    )
}

fn seeded_choice(labels: Vec<String>, selected: usize) -> Result<ComboBox, String> {
    let title = labels.get(selected).ok_or("Selected choice is missing")?.clone();
    let mut widget = ComboBox::simple(labels);
    widget.set_text_input_enabled(false);
    widget
        .set_display_selection(Some(OptionId::from_raw(selected as u64)), title)
        .map_err(|error| error.to_string())?;

    Ok(widget)
}

fn choice(rows: Vec<(String, Action)>, selected: usize, sender: &Emitter) -> Result<ComboBox, String> {
    let mut widget = seeded_choice(rows.iter().map(|(label, _)| label.clone()).collect(), selected)?;
    let emitter = sender.clone();
    widget.set_on_committed(move |value| {
        if let CommittedValue::ExistingOption(id) = value
            && let Some((_, action)) = rows.get(id.raw() as usize)
        {
            emitter.emit(Inbox::Human(action.clone()));
        }
    });

    Ok(widget)
}

pub(super) fn placement(tree: &mut WidgetTree, parent: &WidgetHandle<Flex>, model: &Workspace, sender: &Emitter) -> Result<(), String> {
    let design = model.live.design();
    let target = &model.target;
    let mut places = Vec::new();
    let mut current = 0;
    for entry in design.hierarchy() {
        let node = design.node(&entry.key).expect("current hierarchy");
        for name in node.slot_names() {
            let slot = Slot::new(entry.key.clone(), name);
            if slot == target.slot {
                current = places.len();
            }
            places.push((format!("{} · {name}", entry.key), Action::Destination { slot, stamp: model.stamp }));
        }
    }
    let destinations = choice(places, current, sender)?;

    let entries = design.children(&target.slot).map_err(|error| error.to_string())?;
    let gaps: Vec<_> = entries.iter().map(|entry| Gap::Before(entry.key.clone())).chain([Gap::End]).collect();
    let current = gaps.iter().position(|gap| gap == &target.gap).ok_or("The current gap is unavailable")?;
    let gaps = choice(
        gaps.into_iter()
            .map(|gap| {
                let target = Target { gap, ..target.clone() };
                (target.caption(design), Action::Gap { target })
            })
            .collect(),
        current,
        sender,
    )?;

    let kinds = WidgetKind::ALL;
    let selected = kinds.iter().position(|kind| *kind == model.kind).expect("catalog selection");
    let catalog = choice(
        kinds
            .iter()
            .map(|kind| {
                let entry = kind.describe();
                (format!("{} · {}", entry.group, kind.name()), Action::ChooseKind(*kind))
            })
            .collect(),
        selected,
        sender,
    )?;

    let drop = {
        let emitter = sender.clone();
        let target = target.clone();
        DropZone::new(format!("Drop here · {}", target.caption(design)), move |source| {
            emitter.emit(Inbox::Human(Action::Move {
                source,
                target: target.clone(),
            }));
        })
    };
    let source = Token {
        key:   model.selected.clone(),
        stamp: model.stamp,
    };
    let drop_enabled = model.selected.as_str() != ROOT;
    let operations = flex(
        row().with_wrap(),
        (
            widget(small_button("Insert", sender, Action::Add { target: target.clone() })),
            widget(
                small_button(
                    "Move selected",
                    sender,
                    Action::Move {
                        source,
                        target: target.clone(),
                    },
                )
                .with_enabled(drop_enabled),
            ),
            widget(small_button("Clear destination", sender, Action::Clear { target: target.clone() })),
        ),
    );
    panel(
        tree,
        parent,
        flex(
            column().with_spacing(5.0),
            build(|scope| {
                scope.mount(widget(Label::new("Destination and order")))?;
                scope.mount(widget(destinations))?;
                scope.mount(widget(gaps))?;
                scope.mount(widget(drop))?;
                scope.mount(widget(Label::new("Widget catalog")))?;
                scope.mount(widget(catalog))?;
                scope.mount(operations)?;

                Ok(())
            }),
        ),
    )
}

pub(super) fn optional_text(tree: &WidgetTree, field: &WidgetHandle<TextField>) -> Result<Option<String>, String> {
    let text = tree.read_widget(field, |field| field.text().to_owned()).map_err(|error| error.to_string())?;

    Ok((!text.trim().is_empty()).then_some(text))
}

pub(super) fn optional_note(tree: &WidgetTree, field: &WidgetHandle<TextArea>) -> Result<Option<String>, String> {
    let text = tree.read_widget(field, |field| field.text().to_owned()).map_err(|error| error.to_string())?;

    Ok((!text.trim().is_empty()).then_some(text))
}
