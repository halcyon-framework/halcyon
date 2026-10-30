// SPEC-HAL-319: Widget factory for runtime composition.
//
// Creates Box<dyn Widget> from a type name string + JSON config.
// INV-319-2: Only creates instances of compiled widget types.
// FORBID-319-1: No runtime type creation.
//
// Container widgets that require a child at construction (Container,
// Panel, GroupBox, ScrollArea, Button, ComboBox) provide childless
// `empty()` / `with_text()` / `simple()` variants that the factory uses.
// SplitPane still requires two children at construction and is not
// represented here; a leading/trailing-aware composition action would
// be needed to support it.

use crate::core::layout::FlexParams;
use crate::core::paint::TrackDisplayStyle;
use crate::core::widget::Widget;
use crate::core::widget_tree::NodeId;
use serde_json::Value;

/// Extract FlexParams from a JSON config when any of `grow`, `shrink`, or
/// `basis` keys are present. Returns None if no flex keys are set.
///
/// Flex grow/shrink/basis live on the parent's view of the child tree node
/// (set via `WidgetTree::set_flex`), not on the widget itself, so the
/// factory cannot apply them at construction. Callers (e.g. the agent's
/// `process_add_widget`) call this after `add_child` and apply the result
/// via `tree.set_flex(node_id, params)`.
pub fn extract_flex_params(config: &Value) -> Option<FlexParams> {
    let grow = config
        .get("grow")
        .and_then(|v| v.as_f64())
        .map(|f| f as f32);
    let shrink = config
        .get("shrink")
        .and_then(|v| v.as_f64())
        .map(|f| f as f32);
    let basis = config
        .get("basis")
        .and_then(|v| v.as_f64())
        .map(|f| f as f32);
    if grow.is_none() && shrink.is_none() && basis.is_none() {
        return None;
    }
    Some(FlexParams {
        grow: grow.unwrap_or(0.0),
        shrink: shrink.unwrap_or(1.0),
        basis: basis.unwrap_or(0.0),
    })
}

/// Create a widget from a type name and optional config.
/// Returns None if the type name is not recognized or cannot be
/// constructed standalone.
pub fn create_widget(widget_type: &str, config: &Value) -> Option<Box<dyn Widget>> {
    match widget_type {
        // === Layout ===
        "Flex" => {
            let direction = config
                .get("direction")
                .and_then(|v| v.as_str())
                .unwrap_or("column");
            let spacing = config
                .get("spacing")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0) as f32;
            let mut flex = match direction {
                "row" => crate::widgets::flex::Flex::row(),
                _ => crate::widgets::flex::Flex::column(),
            };
            if spacing > 0.0 {
                flex = flex.with_spacing(spacing);
            }
            // Support align_items config
            if let Some(align) = config.get("align_items").and_then(|v| v.as_str()) {
                use crate::core::layout::Alignment;
                let alignment = match align {
                    "start" => Alignment::Start,
                    "end" => Alignment::End,
                    "center" => Alignment::Center,
                    "stretch" => Alignment::Stretch,
                    _ => Alignment::Start,
                };
                flex = flex.with_align_items(alignment);
            }
            Some(Box::new(flex))
        }
        "Container" => {
            let mut c = crate::widgets::container::Container::empty();
            if let Some(w) = config.get("width").and_then(|v| v.as_f64()) {
                c = c.with_width(w as f32);
            }
            if let Some(h) = config.get("height").and_then(|v| v.as_f64()) {
                c = c.with_height(h as f32);
            }
            Some(Box::new(c))
        }
        "GroupBox" => {
            let title = config
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Group");
            Some(Box::new(crate::widgets::groupbox::GroupBox::empty(title)))
        }
        "Card" => {
            let title = config
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Card");
            // Placeholder child; the agent's add_child wires the real child later.
            let mut panel = crate::widgets::panel::Panel::card(NodeId(0), title);
            if let Some(radius) = config.get("radius").and_then(|v| v.as_f64()) {
                panel = panel.with_radius(radius as f32);
            }
            Some(Box::new(panel))
        }
        "ScrollArea" => Some(Box::new(crate::widgets::scroll_area::ScrollArea::empty())),

        // === Input ===
        "Button" => {
            let text = config
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("Button");
            Some(Box::new(crate::widgets::button::Button::with_text(text)))
        }
        "ComboBox" => {
            let raw_options = config.get("options").and_then(|v| v.as_array());

            // Detect format: first element is an object with "label" → rich;
            // otherwise simple list of strings.
            let rich_pairs: Option<Vec<(String, String)>> = raw_options.and_then(|arr| {
                if arr.first().and_then(|v| v.as_object()).is_some() {
                    Some(
                        arr.iter()
                            .filter_map(|v| {
                                let label = v.get("label")?.as_str()?.to_string();
                                let value = v.get("value")?.as_str()?.to_string();
                                Some((label, value))
                            })
                            .collect(),
                    )
                } else {
                    None
                }
            });

            let simple_labels: Vec<String> = if rich_pairs.is_some() {
                Vec::new()
            } else {
                raw_options
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_else(|| {
                        vec!["Option A".into(), "Option B".into(), "Option C".into()]
                    })
            };

            let allow_empty = config
                .get("allow_empty")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            let empty_label = config
                .get("empty_label")
                .and_then(|v| v.as_str())
                .unwrap_or("—");

            let mut cb = if let Some(pairs) = &rich_pairs {
                let mut display_pairs: Vec<(String, String)> = Vec::new();
                if allow_empty {
                    display_pairs.push((empty_label.to_string(), String::new()));
                }
                display_pairs.extend(pairs.iter().cloned());
                crate::widgets::combo_box::ComboBox::simple_with_values(display_pairs)
            } else {
                let mut display_options: Vec<String> = Vec::new();
                if allow_empty {
                    display_options.push(empty_label.to_string());
                }
                display_options.extend(simple_labels.iter().cloned());
                crate::widgets::combo_box::ComboBox::simple(display_options)
            };

            // Set initial value: explicit default, or first option's label
            let first_label: Option<String> = if let Some(pairs) = &rich_pairs {
                pairs.first().map(|(label, _)| label.clone())
            } else {
                simple_labels.first().cloned()
            };
            let default_value = config
                .get("default")
                .and_then(|v| v.as_str())
                .map(String::from)
                .or(first_label);

            if let Some(val) = default_value {
                cb.set_input_text(val)
                    .expect("unmounted ComboBox accepts initial text");
            }

            Some(Box::new(cb))
        }
        "TextField" => {
            let mut tf = crate::widgets::text_field::TextField::new();
            if let Some(p) = config.get("placeholder").and_then(|v| v.as_str()) {
                tf = tf.with_placeholder(p);
            }
            Some(Box::new(tf))
        }
        "TextArea" => Some(Box::new(crate::widgets::text_area::TextArea::new())),
        "Checkbox" => {
            let mut c = crate::widgets::checkbox::Checkbox::new();
            if let Some(label) = config.get("label").and_then(|v| v.as_str()) {
                c = c.with_label(label);
            }
            Some(Box::new(c))
        }
        "Switch" => {
            let mut s = crate::widgets::switch::Switch::new();
            if let Some(label) = config.get("label").and_then(|v| v.as_str()) {
                s = s.with_label(label);
            }
            Some(Box::new(s))
        }
        "Slider" => {
            let min = config.get("min").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let max = config.get("max").and_then(|v| v.as_f64()).unwrap_or(100.0) as f32;
            let value = config.get("value").and_then(|v| v.as_f64()).unwrap_or(50.0) as f32;
            let style = match config.get("style").and_then(|v| v.as_str()) {
                Some("track") => TrackDisplayStyle::Track,
                Some("pill") => TrackDisplayStyle::Pill,
                Some("radial") => TrackDisplayStyle::Radial,
                _ => TrackDisplayStyle::Bar, // Default to Bar for professional UI
            };
            let mut slider = crate::widgets::slider::Slider::new(min, max)
                .with_value(value)
                .with_display_style(style);
            if config
                .get("show_value")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                slider = slider.with_value_display();
            }
            if let Some(side) = config.get("value_side").and_then(|v| v.as_str()) {
                slider =
                    match side {
                        "left" => slider
                            .with_value_field_side(crate::widgets::slider::ValueFieldSide::Left),
                        "right" => slider
                            .with_value_field_side(crate::widgets::slider::ValueFieldSide::Right),
                        _ => slider,
                    };
            }
            Some(Box::new(slider))
        }
        "SpinBox" => {
            let mut sb = crate::widgets::spin_box::SpinBox::new();
            if let Some(min) = config.get("min").and_then(|v| v.as_i64()) {
                sb = sb.with_min(min);
            }
            if let Some(max) = config.get("max").and_then(|v| v.as_i64()) {
                sb = sb.with_max(max);
            }
            if let Some(step) = config.get("step").and_then(|v| v.as_i64()) {
                sb = sb.with_step(step);
            }
            if let Some(value) = config.get("value").and_then(|v| v.as_i64()) {
                sb = sb.with_value(value);
            }
            if let Some(label) = config.get("label").and_then(|v| v.as_str()) {
                sb = sb.with_label(label);
            }
            Some(Box::new(sb))
        }
        "RadioGroup" => {
            let count = config
                .get("options")
                .and_then(|v| v.as_array())
                .map(|arr| arr.len())
                .unwrap_or(3);
            let members: Vec<crate::widgets::radio_group::RadioId> = (0..count as u32)
                .map(crate::widgets::radio_group::RadioId)
                .collect();
            Some(Box::new(
                crate::widgets::radio_group_widget::RadioGroup::new(&members),
            ))
        }

        // === Display ===
        "Label" => {
            let text = config
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("Label");
            let mut label = crate::widgets::label::Label::new(text);

            // Font size override
            if let Some(size) = config.get("size").and_then(|v| v.as_f64()) {
                label = label.with_size(size as f32);
            }

            // Named color tokens → concrete Color values.
            // Hardcoded approximations of common semantic colors for wireframe.
            // Production code should resolve from theme at paint time.
            if let Some(color_name) = config.get("color").and_then(|v| v.as_str()) {
                let to_srgb = |r: u8, g: u8, b: u8| {
                    crate::core::paint::Color::from_srgb(
                        r as f32 / 255.0,
                        g as f32 / 255.0,
                        b as f32 / 255.0,
                        1.0,
                    )
                };
                let color = match color_name {
                    "muted" => to_srgb(140, 140, 140),
                    "secondary" => to_srgb(100, 100, 100),
                    "warning" => to_srgb(200, 150, 0),
                    "error" => to_srgb(200, 50, 50),
                    "success" => to_srgb(50, 160, 50),
                    "info" => to_srgb(50, 100, 200),
                    _ => to_srgb(0, 0, 0),
                };
                label = label.with_color(color);
            }

            // for_widget_id: set by ref resolution post-compose. When present,
            // clicking this label dispatches to the target widget.
            if let Some(target_id) = config.get("for_widget_id").and_then(|v| v.as_u64()) {
                label.set_for_widget(target_id);
            }

            Some(Box::new(label))
        }
        "ProgressBar" => {
            let value = config.get("value").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let mut pb = crate::widgets::progress_bar::ProgressBar::new();
            pb.set_value(value);
            Some(Box::new(pb))
        }
        "Divider" => {
            let orientation = config
                .get("orientation")
                .and_then(|v| v.as_str())
                .unwrap_or("horizontal");
            Some(Box::new(match orientation {
                "vertical" => crate::widgets::divider::Divider::vertical(),
                _ => crate::widgets::divider::Divider::horizontal(),
            }))
        }

        // === Spacers ===
        "FixedSpacer" => {
            let h = config.get("height").and_then(|v| v.as_f64()).unwrap_or(8.0) as f32;
            Some(Box::new(
                crate::widgets::fixed_spacer::FixedSpacer::vertical(h),
            ))
        }
        "FlexSpacer" => Some(Box::new(crate::widgets::flex_spacer::FlexSpacer::new())),

        "SectionHeader" => {
            let text = config
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("Section");
            let mut sh = crate::widgets::section_header::SectionHeader::new(text);
            if let Some(secondary) = config.get("secondary").and_then(|v| v.as_str()) {
                sh = sh.with_secondary(secondary);
            }
            Some(Box::new(sh))
        }

        "AuxiliaryText" => {
            let text = config.get("text").and_then(|v| v.as_str()).unwrap_or("");
            Some(Box::new(
                crate::widgets::auxiliary_text::AuxiliaryText::new(text),
            ))
        }

        "TextBlock" => {
            let text = config.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let mut tb = crate::widgets::text_block::TextBlock::new(text);
            if let Some(size) = config.get("font_size").and_then(|v| v.as_f64()) {
                tb = tb.with_size(size as f32);
            }
            if let Some(align) = config.get("align").and_then(|v| v.as_str()) {
                use crate::core::paragraph::TextAlign;
                let alignment = match align {
                    "center" => TextAlign::Center,
                    "right" => TextAlign::Right,
                    _ => TextAlign::Left,
                };
                tb = tb.with_align(alignment);
            }
            Some(Box::new(tb))
        }

        "BusyIndicator" => {
            let mut bi = crate::widgets::busy_indicator::BusyIndicator::new();
            if let Some(label) = config.get("label").and_then(|v| v.as_str()) {
                bi = bi.with_label(label);
            }
            Some(Box::new(bi))
        }

        "Gauge" => {
            let mut g = crate::widgets::gauge::Gauge::new();
            if let Some(value) = config.get("value").and_then(|v| v.as_f64()) {
                g = g.with_value(value);
            }
            if let Some(label) = config.get("label").and_then(|v| v.as_str()) {
                let mut cfg = crate::widgets::gauge::GaugeConfig::default();
                cfg.label = Some(label.to_string());
                if let Some(min) = config.get("min").and_then(|v| v.as_f64()) {
                    cfg.min = min;
                }
                if let Some(max) = config.get("max").and_then(|v| v.as_f64()) {
                    cfg.max = max;
                }
                g = g.with_config(cfg);
                // Re-apply value after config (config changes range)
                if let Some(value) = config.get("value").and_then(|v| v.as_f64()) {
                    g = g.with_value(value);
                }
            } else {
                // No label but maybe min/max
                let has_range = config.get("min").is_some() || config.get("max").is_some();
                if has_range {
                    let mut cfg = crate::widgets::gauge::GaugeConfig::default();
                    if let Some(min) = config.get("min").and_then(|v| v.as_f64()) {
                        cfg.min = min;
                    }
                    if let Some(max) = config.get("max").and_then(|v| v.as_f64()) {
                        cfg.max = max;
                    }
                    g = g.with_config(cfg);
                    if let Some(value) = config.get("value").and_then(|v| v.as_f64()) {
                        g = g.with_value(value);
                    }
                }
            }
            Some(Box::new(g))
        }

        "LinearGauge" => {
            let mut cfg = crate::widgets::linear_gauge::LinearGaugeConfig::default();
            if let Some(min) = config.get("min").and_then(|v| v.as_f64()) {
                cfg.min = min;
            }
            if let Some(max) = config.get("max").and_then(|v| v.as_f64()) {
                cfg.max = max;
            }
            if let Some(label) = config.get("label").and_then(|v| v.as_str()) {
                cfg.label = Some(label.to_string());
            }
            let value = config
                .get("value")
                .and_then(|v| v.as_f64())
                .unwrap_or(cfg.min);
            Some(Box::new(
                crate::widgets::linear_gauge::LinearGauge::new(cfg).with_value(value),
            ))
        }

        "Sparkline" => {
            let mut sl = crate::widgets::sparkline::Sparkline::new();
            if let Some(data) = config.get("data").and_then(|v| v.as_array()) {
                let values: Vec<f64> = data.iter().filter_map(|v| v.as_f64()).collect();
                sl = sl.with_data(values);
            }
            Some(Box::new(sl))
        }

        "TimePicker" => {
            let hour = config.get("hour").and_then(|v| v.as_u64()).unwrap_or(12) as u8;
            let minute = config.get("minute").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
            let second = config
                .get("second")
                .and_then(|v| v.as_u64())
                .map(|n| n as u8);
            let value = crate::widgets::time_picker::TimeValue {
                hour,
                minute,
                second,
            };
            let mut tp = crate::widgets::time_picker::TimePicker::new(value);
            if config
                .get("show_seconds")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                tp = tp.with_seconds(true);
            }
            Some(Box::new(tp))
        }

        "DatePickerField" => Some(Box::new(
            crate::widgets::date_picker_field::DatePickerField::new(),
        )),

        "ColorPickerField" => Some(Box::new(
            crate::widgets::color_picker_field::ColorPickerField::new(),
        )),

        "SegmentedControl" => {
            let segments: Vec<crate::widgets::segmented_control::Segment> = config
                .get("options")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str())
                        .map(|s| crate::widgets::segmented_control::Segment::new(s))
                        .collect()
                })
                .unwrap_or_else(|| {
                    vec![
                        crate::widgets::segmented_control::Segment::new("Option A"),
                        crate::widgets::segmented_control::Segment::new("Option B"),
                    ]
                });
            let selected = config.get("selected").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let selected = selected.min(segments.len().saturating_sub(1));
            Some(Box::new(
                crate::widgets::segmented_control::SegmentedControl::new(segments, selected),
            ))
        }

        "RangeSlider" => {
            let min = config.get("min").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let max = config.get("max").and_then(|v| v.as_f64()).unwrap_or(100.0) as f32;
            let low = config
                .get("low")
                .and_then(|v| v.as_f64())
                .unwrap_or(min as f64) as f32;
            let high = config
                .get("high")
                .and_then(|v| v.as_f64())
                .unwrap_or(max as f64) as f32;
            let mut rs = crate::widgets::range_slider::RangeSlider::new(min, max, low, high);
            if let Some(label) = config.get("label").and_then(|v| v.as_str()) {
                rs = rs.with_label(label);
            }
            Some(Box::new(rs))
        }

        _ => None,
    }
}

/// List of all widget types the factory can create.
pub fn available_types() -> &'static [&'static str] {
    &[
        // Layout
        "Flex",
        "Container",
        "GroupBox",
        "Card",
        "ScrollArea",
        // Input
        "Button",
        "ComboBox",
        "TextField",
        "TextArea",
        "Checkbox",
        "Switch",
        "Slider",
        "SpinBox",
        "RadioGroup",
        "SegmentedControl",
        "RangeSlider",
        "TimePicker",
        "DatePickerField",
        "ColorPickerField",
        "TagInput", // Future — complex setup, placeholder
        // Display
        "Label",
        "AuxiliaryText",
        "TextBlock",
        "SectionHeader",
        "ProgressBar",
        "BusyIndicator",
        "Gauge",
        "LinearGauge",
        "Sparkline",
        "Divider",
        // Spacers
        "FixedSpacer",
        "FlexSpacer",
    ]
}
