//! Standard editable controls projected from the selected type's property schema.

use halcyon::{
    core::composition::{MountError, MountScope, build, flex, widget},
    prelude::{Flex, Label, TextField, WidgetHandle, WidgetTree},
    widgets::{checkbox::Checkbox, combo_box::ComboBox, section_header::SectionHeader, text_area::TextArea},
};
use halcyon_wireframe::{
    Command, Design, Key, LIMITS, Node, WidgetKind, WidgetSpec,
    catalog::{AlignItems, Direction, Property, TextAlignment, TrackStyle, ValueSide},
    document::ROOT,
};
use serde_json::{Map, Number, Value, json};

use super::{column, panel, row, seeded_choice, small_button};
use crate::editor::{Action, Emitter, Token, workspace::Workspace};

pub(in crate::editor) struct Inspector {
    kind:       WidgetKind,
    properties: Vec<InspectorField>,
    placement:  Vec<InspectorField>,
    pub hint:   WidgetHandle<TextArea>,
    pub note:   WidgetHandle<TextArea>,
}

struct InspectorField {
    name:    String,
    old:     Value,
    control: FieldControl,
}

enum FieldControl {
    Text(WidgetHandle<TextField>, TextMode),
    Bool(WidgetHandle<Checkbox>),
    Choice(WidgetHandle<ComboBox>, Vec<Value>),
}

#[derive(Clone, Copy)]
enum TextMode {
    Plain,
    Optional,
    Float { nullable: bool },
    Signed,
    Unsigned,
    Json,
}

impl TextMode {
    fn for_type(ty: &str, value: &Value) -> Self {
        match ty {
            "String" if !value.as_str().is_some_and(|text| text.contains(['\n', '\r'])) => Self::Plain,
            "Option<String>" if !value.as_str().is_some_and(|text| text.contains(['\n', '\r'])) => Self::Optional,
            "f32" | "f64" => Self::Float { nullable: false },
            "Option<f32>" | "Option<f64>" => Self::Float { nullable: true },
            "i64" => Self::Signed,
            "u8" | "usize" => Self::Unsigned,
            _ => Self::Json,
        }
    }

    fn caption(self, value: &Value) -> String {
        match self {
            Self::Plain | Self::Optional => value.as_str().unwrap_or("").into(),
            Self::Float { nullable: true } if value.is_null() => String::new(),
            _ => value.to_string(),
        }
    }

    fn parse(self, text: String) -> Result<Value, String> {
        match self {
            Self::Plain => Ok(Value::String(text)),
            Self::Optional if text.trim().is_empty() => Ok(Value::Null),
            Self::Optional => Ok(Value::String(text)),
            Self::Float { nullable: true } if text.trim().is_empty() => Ok(Value::Null),
            Self::Float { .. } => text
                .trim()
                .parse::<f64>()
                .ok()
                .and_then(Number::from_f64)
                .map(Value::Number)
                .ok_or_else(|| "Enter a finite number".into()),
            Self::Signed => text.trim().parse::<i64>().map(Value::from).map_err(|_| "Enter a whole number".into()),
            Self::Unsigned => text
                .trim()
                .parse::<u64>()
                .map(Value::from)
                .map_err(|_| "Enter a nonnegative whole number".into()),
            Self::Json => serde_json::from_str(&text).map_err(|error| error.to_string()),
        }
    }
}

impl InspectorField {
    fn read_change(&self, tree: &WidgetTree) -> Result<Option<Value>, String> {
        let value = match &self.control {
            FieldControl::Bool(handle) => tree
                .read_widget(handle, |widget| Value::Bool(widget.is_checked()))
                .map_err(|error| error.to_string())?,
            FieldControl::Choice(handle, values) => {
                let choice = tree.read_widget(handle, ComboBox::selected_option).map_err(|error| error.to_string())?;
                let Some(choice) = choice else {
                    // A fresh ComboBox seed may still await its child observation.
                    return Ok(None);
                };
                values
                    .get(choice.raw() as usize)
                    .cloned()
                    .ok_or_else(|| format!("{} · Choice is unavailable", self.name))?
            }
            FieldControl::Text(handle, mode) => {
                let text = tree.read_widget(handle, |field| field.text().to_owned()).map_err(|error| error.to_string())?;
                // Compare the displayed draft before parsing. In particular,
                // the untouched caption for Some("") must preserve that value.
                if text == mode.caption(&self.old) {
                    return Ok(None);
                }
                mode.parse(text).map_err(|error| format!("{} · {error}", self.name))?
            }
        };

        Ok((value != self.old).then_some(value))
    }
}

impl Inspector {
    pub fn configuration(&self, tree: &WidgetTree, key: Key) -> Result<Command, String> {
        let read = |fields: &[InspectorField]| {
            let mut patch = Map::new();
            for field in fields {
                if let Some(value) = field.read_change(tree)? {
                    patch.insert(field.name.clone(), value);
                }
            }
            Ok::<_, String>(patch)
        };

        let properties = read(&self.properties)?;
        let properties = (!properties.is_empty())
            .then(|| serde_json::from_value(json!({"kind": self.kind, "properties": properties})).map_err(|error| format!("Properties · {error}")))
            .transpose()?;
        let flex = serde_json::from_value(Value::Object(read(&self.placement)?)).map_err(|error| format!("Flex · {error}"))?;

        Ok(Command::ConfigureWidget { key, properties, flex })
    }
}

struct PropertySeed {
    name:    &'static str,
    old:     Value,
    control: SeedControl,
}

enum SeedControl {
    Text(TextMode),
    Bool(bool),
    Choice(Box<ComboBox>, Vec<Value>),
}

impl PropertySeed {
    fn prepare(design: &Design, node: &Node, property: &Property, old: Value) -> Result<Self, String> {
        let control = if let Some(options) = property_choices(design, node, property) {
            let selected = options
                .iter()
                .position(|(_, value)| *value == old)
                .ok_or_else(|| format!("{} · Current choice is unavailable", property.name))?;
            let (labels, values) = options.into_iter().unzip();
            SeedControl::Choice(Box::new(seeded_choice(labels, selected)?), values)
        } else if let Some(value) = old.as_bool() {
            SeedControl::Bool(value)
        } else {
            let mode = if node.widget.kind() == WidgetKind::TextArea {
                TextMode::Json
            } else {
                TextMode::for_type(property.value_type, &old)
            };
            SeedControl::Text(mode)
        };

        Ok(Self {
            name: property.name,
            old,
            control,
        })
    }

    fn mount(self, scope: &mut MountScope<'_>) -> Result<InspectorField, MountError> {
        let control = match self.control {
            SeedControl::Bool(value) => FieldControl::Bool(scope.mount(widget(Checkbox::checked(value).with_label(self.name)).capture())?),
            SeedControl::Choice(choice, values) => {
                scope.mount(widget(Label::new(self.name)))?;
                FieldControl::Choice(scope.mount(widget(*choice).capture())?, values)
            }
            SeedControl::Text(mode) => {
                let title = match mode {
                    TextMode::Json => format!("{} · JSON", self.name),
                    _ => self.name.into(),
                };
                scope.mount(widget(Label::new(title)))?;
                let editor = TextField::new().with_text(mode.caption(&self.old)).with_max_len(Some(LIMITS.design_bytes));
                let editor = if matches!(mode, TextMode::Float { nullable: true }) {
                    editor.with_placeholder("Default when blank")
                } else {
                    editor
                };
                FieldControl::Text(scope.mount(widget(editor).capture())?, mode)
            }
        };

        Ok(InspectorField {
            name: self.name.into(),
            old: self.old,
            control,
        })
    }
}

fn enum_choices<T: serde::Serialize>(options: &[(&str, T)]) -> Vec<(String, Value)> {
    options
        .iter()
        .map(|(label, value)| ((*label).into(), serde_json::to_value(value).expect("catalog enum serializes")))
        .collect()
}

fn property_choices(design: &Design, node: &Node, property: &Property) -> Option<Vec<(String, Value)>> {
    let options = match (&node.widget, property.name) {
        (WidgetSpec::Label(_), "target") => std::iter::once(("No target".into(), Value::Null))
            .chain(
                design
                    .hierarchy()
                    .into_iter()
                    .filter(|row| row.kind.accepts_label_target())
                    .map(|row| (format!("{} · {}", row.key, row.kind.name()), Value::from(row.key.0))),
            )
            .collect(),
        (WidgetSpec::TabLayout(options), "selected") => options
            .panels
            .iter()
            .map(|panel| (panel.label.clone(), Value::from(panel.key.clone())))
            .collect(),
        (WidgetSpec::ComboBox(options), field @ ("value" | "default")) => {
            let empty = if field == "value" { "Use default" } else { "No default" };
            std::iter::once((empty.into(), Value::Null))
                .chain(
                    options
                        .options
                        .iter()
                        .map(|choice| (format!("{} · {}", choice.label, choice.value), Value::from(choice.value.clone()))),
                )
                .collect()
        }
        (WidgetSpec::RadioGroup(options), "selected") => std::iter::once(("No selection".into(), Value::Null))
            .chain(
                options
                    .options
                    .iter()
                    .map(|choice| (format!("{} · {}", choice.label, choice.value), Value::from(choice.value.clone()))),
            )
            .collect(),
        (WidgetSpec::SegmentedControl(options), "selected") => options
            .options
            .iter()
            .enumerate()
            .filter(|(_, segment)| segment.enabled)
            .map(|(index, segment)| (segment.label.clone(), Value::from(index)))
            .collect(),
        (WidgetSpec::Flex(_), "direction") if node.key.as_str() == ROOT => enum_choices(&[("Column", Direction::Column)]),
        (WidgetSpec::Divider(_), "orientation") => enum_choices(&[("Horizontal", Direction::Row), ("Vertical", Direction::Column)]),
        _ => match property.value_type {
            "Direction" => enum_choices(&[("Row", Direction::Row), ("Column", Direction::Column)]),
            "AlignItems" => enum_choices(&[
                ("Start", AlignItems::Start),
                ("Center", AlignItems::Center),
                ("End", AlignItems::End),
                ("Stretch", AlignItems::Stretch),
            ]),
            "TextAlignment" => enum_choices(&[
                ("Left", TextAlignment::Left),
                ("Center", TextAlignment::Center),
                ("Right", TextAlignment::Right),
            ]),
            "TrackStyle" => enum_choices(&[
                ("Track", TrackStyle::Track),
                ("Bar", TrackStyle::Bar),
                ("Pill", TrackStyle::Pill),
                ("Radial", TrackStyle::Radial),
            ]),
            "ValueSide" => enum_choices(&[("Left", ValueSide::Left), ("Right", ValueSide::Right)]),
            _ => return None,
        },
    };

    Some(options)
}

pub(in crate::editor) fn inspector(tree: &mut WidgetTree, parent: &WidgetHandle<Flex>, model: &Workspace, sender: &Emitter) -> Result<Inspector, String> {
    let node = model.live.design().node(&model.selected).ok_or("Selected entry is absent")?;
    let kind = node.widget.kind();
    let source = Token {
        key:   node.key.clone(),
        stamp: model.stamp,
    };
    let schema = kind.describe();
    let serialized = serde_json::to_value(&node.widget).map_err(|error| error.to_string())?;
    let properties = serialized["properties"].as_object().ok_or("Configuration has no property record")?;
    let seeds = schema
        .properties
        .iter()
        .map(|property| PropertySeed::prepare(model.live.design(), node, property, properties[property.name].clone()))
        .collect::<Result<Vec<_>, _>>()?;
    let placement = serde_json::to_value(node.placement()).map_err(|error| error.to_string())?;

    panel(
        tree,
        parent,
        flex(
            column().with_spacing(5.0),
            build(|scope| {
                scope.mount(widget(SectionHeader::new(format!("{} · {}", node.key, kind.name()))))?;

                let fields = seeds.into_iter().map(|seed| seed.mount(scope)).collect::<Result<Vec<_>, _>>()?;

                let placement = scope.mount(flex(
                    row(),
                    build(|scope| {
                        let mut fields = Vec::new();
                        for name in ["grow", "shrink", "basis"] {
                            let value = placement[name].clone();
                            let (_, control) = scope.mount(
                                flex(
                                    column(),
                                    (widget(Label::new(name)), widget(TextField::new().with_text(value.to_string()).with_max_len(Some(32))).capture()),
                                )
                                .with_flex(halcyon::core::layout::FlexParams::flexible(1.0)),
                            )?;
                            fields.push(InspectorField {
                                name:    name.into(),
                                old:     value,
                                control: FieldControl::Text(control, TextMode::Float { nullable: false }),
                            });
                        }
                        Ok(fields)
                    }),
                ))?;

                scope.mount(flex(
                    row().with_wrap(),
                    (
                        widget(small_button("Apply properties", sender, Action::Properties { source: source.clone() })),
                        widget(small_button("Remove", sender, Action::Remove { source: source.clone() }).with_enabled(node.key.as_str() != ROOT)),
                    ),
                ))?;
                let (hint, _) = scope.mount(flex(
                    column().with_spacing(4.0),
                    (
                        widget(
                            TextArea::new()
                                .with_placeholder("Hint")
                                .with_text(node.hint.as_deref().unwrap_or(""))
                                .with_fixed_height(42.0),
                        )
                        .capture(),
                        widget(small_button("Apply hint", sender, Action::Hint { source: source.clone() })),
                    ),
                ))?;
                let (note, _) = scope.mount(flex(
                    column().with_spacing(4.0),
                    (
                        widget(
                            TextArea::new()
                                .with_placeholder("Design note")
                                .with_text(node.note.as_deref().unwrap_or(""))
                                .with_fixed_height(42.0),
                        )
                        .capture(),
                        widget(small_button("Apply note", sender, Action::Note { source })),
                    ),
                ))?;

                Ok(Inspector {
                    kind,
                    properties: fields,
                    placement,
                    hint,
                    note,
                })
            }),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use halcyon::{
        core::{
            app::{EngineTicker, layout_tree},
            composition::mount,
            layout::Constraints,
            math::Size,
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };
    use halcyon_wireframe::{LiveDocument, Slot, catalog::ComboOptions};
    use std::time::Instant;

    fn property(node: &Node, name: &str) -> &'static Property {
        node.widget.kind().describe().properties.iter().find(|field| field.name == name).unwrap()
    }

    #[test]
    fn ordinary_choices_use_typed_values_and_current_reference_candidates() {
        let mut design = Design::blank();
        let label = Node::new("label", WidgetKind::Label.defaults());
        let tab = Node::new("tabs", WidgetKind::TabLayout.defaults());
        let slider = Node::new("slider", WidgetKind::Slider.defaults());
        let text_block = Node::new("text", WidgetKind::TextBlock.defaults());
        design
            .root
            .slots
            .insert("content".into(), vec![label.clone(), tab.clone(), slider.clone(), text_block.clone()]);
        let variants = |node: &Node, name| property_choices(&design, node, property(node, name)).unwrap();

        assert_eq!(variants(&design.root, "direction"), vec![("Column".into(), json!("column"))]);
        assert_eq!(variants(&design.root, "align_items")[1], ("Center".into(), json!("center")));
        assert_eq!(variants(&text_block, "align")[2], ("Right".into(), json!("right")));
        assert_eq!(variants(&slider, "style")[2], ("Pill".into(), json!("pill")));
        assert_eq!(variants(&slider, "value_side")[0], ("Left".into(), json!("left")));
        assert_eq!(variants(&tab, "selected"), vec![("Main".into(), json!("main")), ("Details".into(), json!("details"))]);
        assert_eq!(variants(&label, "target"), vec![("No target".into(), Value::Null), ("slider · Slider".into(), json!("slider"))]);
    }

    #[test]
    fn checked_choice_clear_produces_a_null_patch() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let choice = seeded_choice(vec!["No target".into(), "field · TextField".into()], 0).unwrap();
        let handle = mount(&mut tree, root, widget(choice).capture()).unwrap();
        let field = InspectorField {
            name:    "target".into(),
            old:     json!("field"),
            control: FieldControl::Choice(handle, vec![Value::Null, json!("field")]),
        };
        let mut ticker = EngineTicker::new(Instant::now());
        ticker.begin_frame();
        {
            let _layout = LayoutAuthorityGuard::enter();
            layout_tree(
                &mut tree,
                root,
                Constraints::tight(Size::new(400.0, 100.0)),
                &Theme::default(),
                &mut FontManagerTextEngine::new_with_system_ui(),
                None,
            );
        }
        assert_eq!(field.read_change(&tree).unwrap(), Some(Value::Null));
    }

    #[test]
    fn applying_a_checkbox_keeps_an_untouched_optional_empty_string() {
        let mut design = Design::blank();
        let key = Key::from("channel");
        let node = Node::new(
            key.clone(),
            WidgetSpec::ComboBox(ComboOptions {
                label: Some(String::new()),
                ..ComboOptions::default()
            }),
        );
        design.root.slots.insert("content".into(), vec![node.clone()]);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let host = mount(&mut tree, root, widget(Flex::column()).capture()).unwrap();
        let mut live = LiveDocument::mount(&mut tree, &host, design.clone()).unwrap();
        let label = PropertySeed::prepare(&design, &node, property(&node, "label"), json!("")).unwrap();
        let mut allow_empty = PropertySeed::prepare(&design, &node, property(&node, "allow_empty"), json!(false)).unwrap();
        allow_empty.control = SeedControl::Bool(true);
        let properties = mount(&mut tree, root, flex(column(), build(|scope| Ok(vec![label.mount(scope)?, allow_empty.mount(scope)?])))).unwrap();
        let hint = mount(&mut tree, root, widget(TextArea::new()).capture()).unwrap();
        let note = mount(&mut tree, root, widget(TextArea::new()).capture()).unwrap();
        let inspector = Inspector {
            kind: WidgetKind::ComboBox,
            properties,
            placement: Vec::new(),
            hint,
            note,
        };

        let edit = inspector.configuration(&tree, key.clone()).unwrap();
        live.execute(&mut tree, edit).unwrap();
        let WidgetSpec::ComboBox(options) = &live.design().node(&key).unwrap().widget else {
            panic!("ComboBox")
        };
        assert!(options.allow_empty);
        assert_eq!(options.label, Some(String::new()));
    }

    #[test]
    fn inspector_reads_checked_controls_and_emits_the_same_partial_property_command() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let host = mount(&mut tree, root, widget(Flex::column()).capture()).unwrap();
        let field = mount(&mut tree, root, widget(TextField::new().with_text("12")).capture()).unwrap();
        let hint = mount(&mut tree, root, widget(TextArea::new()).capture()).unwrap();
        let note = mount(&mut tree, root, widget(TextArea::new()).capture()).unwrap();
        let mut design = Design::blank();
        let key = Key::from("a-label");
        design
            .root
            .slots
            .insert("content".into(), vec![Node::new(key.clone(), WidgetKind::Label.defaults())]);
        let mut live = LiveDocument::mount(&mut tree, &host, design).unwrap();
        let mut inspector = Inspector {
            kind: WidgetKind::Label,
            properties: vec![InspectorField {
                name:    "size".into(),
                old:     Value::Null,
                control: FieldControl::Text(field.clone(), TextMode::Float { nullable: true }),
            }],
            placement: Vec::new(),
            hint,
            note,
        };
        let command = inspector.configuration(&tree, key.clone()).unwrap();
        live.execute(&mut tree, command).unwrap();
        let WidgetSpec::Label(options) = &live.design().children(&Slot::content("root")).unwrap()[0].widget else {
            panic!("mounted Label");
        };
        assert_eq!(options.size, Some(12.0));
        assert_eq!(options.text, "Label");

        assert!(tree.set_text_field_text(&field, "not a number").unwrap());
        assert!(inspector.configuration(&tree, key.clone()).is_err());
        assert_eq!(live.history().undo, 1);
        assert!(tree.set_text_field_text(&field, "13").unwrap());
        let command = inspector.configuration(&tree, key.clone()).unwrap();
        live.execute(&mut tree, command).unwrap();
        assert_eq!(live.history().undo, 2);

        inspector.properties[0].old = json!(13.0);
        assert!(tree.set_text_field_text(&field, "").unwrap());
        let command = inspector.configuration(&tree, key.clone()).unwrap();
        live.execute(&mut tree, command).unwrap();
        let WidgetSpec::Label(options) = &live.design().node(&key).unwrap().widget else {
            panic!("Label")
        };
        assert_eq!(options.size, None);
    }
}
