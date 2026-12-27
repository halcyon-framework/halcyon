use super::{DisplayText, DisplayValue, InspectorInvalidation, InspectorProperty, InspectorTarget, PropertyOutcome, WorkKind, WorkOutcome, WorkPolicy};
use crate::{
    core::{
        app::anchored_popover,
        layout_transition::InterpolatedVisualRects,
        math::RectF,
        paint::{LAYER_OVERLAY, PaintSink},
        scene::SceneBuilder,
        text_engine::{GlyphRun, TextEngine},
        theme::Theme,
        widget_tree::{NodeId, OwnedWidgetPresentationGeometry, WidgetTree},
    },
    utils::id::TreeWidgetId,
    widgets::{container::Container, flex::Flex, screen_host::ScreenHost, scroll_area::ScrollArea},
};
use std::borrow::Cow;

const HEADER: &str = "Halcyon Inspector";
const CLOSE_CONTROL: &str = "Ctrl+Shift+I Close";
const HOVER_CONTROL: &str = "Ctrl+Shift+U Select hover";
const BROWSE_CONTROL: &str = "Ctrl+Shift+J/K Browse  ·  Ctrl+Shift+P Preview";

#[derive(Clone, PartialEq)]
pub(crate) struct PanelSnapshot {
    viewport: RectF,
    target:   InspectorTarget,
    name:     DisplayText,
    parent:   Option<TreeWidgetId>,
    rect:     Option<RectF>,
    outline:  Option<(RectF, RectF)>,
    retired:  bool,
    values:   bool,
    display:  Option<PanelDisplay>,
    property: Option<(InspectorProperty, PropertyOutcome)>,
    effects:  Option<InspectorInvalidation>,
    work:     Option<(WorkKind, WorkPolicy, WorkOutcome)>,
    layout:   Option<(u32, u32)>,
    painted:  bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PanelDisplay {
    Text(DisplayText),
    Progress(u32),
}

pub(crate) fn snapshot_panel(tree: &WidgetTree, root: NodeId, scale: f32, interpolated: &InterpolatedVisualRects) -> Option<PanelSnapshot> {
    let inspector = &tree.inspector_state;
    if !inspector.is_enabled() {
        return None;
    }

    let panel = inspector.with_recording(|recording| recording.panel.clone()).flatten()?;
    // SPEC-HAL-426 INV-426-PANEL retains one host-local presentation. Other hosts
    // and higher authority modal/popover content keep their own visual scopes.
    if !panel.root.is_live()
        || tree.widget_id_for_node(root) != Some(panel.root.owner())
        || tree.has_modal_composition_for(root)
        || anchored_popover::admitted(tree)
    {
        return None;
    }

    let viewport = tree.get_absolute_paint_rect(root)?;
    if !finite_rect(viewport) || viewport.width <= 16.0 || viewport.height <= 16.0 {
        return None;
    }

    let selection = panel.selection;
    let target = selection.mount.inspector_target();
    let retired = !selection.mount.is_live();
    let node = (!retired)
        .then(|| tree.find_node_by_widget_id(target.widget_id))
        .flatten()
        .filter(|&node| tree.is_descendant_or_same(node, root) && tree.participates_in_frame(node) && tree.composite_presentation_visible(node));
    let parent = node.and_then(|node| tree.parent(node)).and_then(|parent| tree.widget_id_for_node(parent));
    let rect = node.and_then(|node| tree.get_absolute_paint_rect(node)).filter(|&rect| finite_rect(rect));
    let outline = node.and_then(|node| {
        let geometry = inspection_geometry(tree, node, scale)?;
        let mut ancestor = node;
        // The layout clip owner declines rounded clips. Decline interpolation
        // too when its visual clip basis is different from the completed layout.
        loop {
            if tree.widget_id_for_node(ancestor).is_some_and(|id| interpolated.contains_key(&id)) {
                return None;
            }
            if ancestor == root {
                break;
            }
            ancestor = tree.parent(ancestor)?;
        }

        let displayed = geometry.rect.translate(-geometry.cumulative_scroll.0, -geometry.cumulative_scroll.1);
        let clip = geometry.clip.intersection(&viewport)?;
        displayed.intersection(&clip).filter(|r| r.width > 0.0 && r.height > 0.0)?;
        Some((displayed, clip))
    });

    Some(PanelSnapshot {
        viewport,
        target,
        name: selection.name,
        parent,
        rect,
        outline,
        retired,
        values: selection.values,
        // Bit identities keep NaN facts stable across identical clean frames.
        display: selection.display.map(|value| match value {
            DisplayValue::Text(value) => PanelDisplay::Text(value),
            DisplayValue::Progress(value) => PanelDisplay::Progress(value.to_bits()),
        }),
        property: selection.recent.property,
        effects: selection.recent.effects,
        work: selection.recent.work,
        layout: selection
            .recent
            .layout
            .map(|result| (result.size.width.to_bits(), result.size.height.to_bits())),
        painted: selection.recent.paint.is_some(),
    })
}

pub(super) fn inspection_geometry(tree: &WidgetTree, node: NodeId, scale: f32) -> Option<OwnedWidgetPresentationGeometry> {
    // SPEC-HAL-426 INV-426-PANEL: the shared geometry query reads ancestor clip
    // and scroll hooks. Omit an uncertain outline rather than reenter app code.
    let mut parent = tree.parent(node);
    while let Some(ancestor) = parent {
        let widget: &dyn std::any::Any = tree.node(ancestor)?.widget.as_ref();
        if !(widget.is::<ScreenHost>() || widget.is::<Flex>() || widget.is::<Container>() || widget.is::<ScrollArea>()) {
            return None;
        }
        parent = tree.parent(ancestor);
    }

    tree.own_presentation_geometry(node, scale)
}

fn finite_rect(rect: RectF) -> bool {
    rect.x.is_finite() && rect.y.is_finite() && rect.width.is_finite() && rect.height.is_finite()
}

pub(crate) fn paint_panel(builder: &mut SceneBuilder, text: &mut dyn TextEngine, theme: &Theme, panel: &PanelSnapshot) {
    let foreground = theme.colors.typography.primary;
    let accent = theme.colors.accents.primary;
    let layer = LAYER_OVERLAY + 24;
    if let Some((outline, clip)) = panel.outline {
        builder.begin_clip(clip, None);
        PaintSink::push_border_rect(builder, outline, accent, 1.5, layer, None);
        builder.end_clip();
    }

    let font = (theme.typography.font_size * 0.88).clamp(10.0, 17.0);
    let title_font = font + 1.0;
    let title = text.shape(HEADER, title_font);
    let row_height = text.shape("Mg", font).height.max(font) + 2.0;
    let title_height = title.height.max(title_font) + 5.0;
    let margin = 8.0_f32.min(panel.viewport.width * 0.05).min(panel.viewport.height * 0.05);
    let inset = 9.0_f32.min(panel.viewport.width * 0.12);
    let width = (panel.viewport.width - 2.0 * margin).min(350.0);
    let available_height = panel.viewport.height - 2.0 * margin;
    let rows = panel.rows();
    let capacity = ((available_height - 2.0 * inset - title_height) / row_height).max(0.0) as usize;
    let height = (2.0 * inset + title_height + capacity.min(rows.len()) as f32 * row_height).min(available_height);
    let bounds = panel_bounds(panel, width, height, margin);
    let text_width = (bounds.width - 2.0 * inset).max(0.0);

    // SPEC-HAL-426 INV-426-PANEL emits scene primitives only, without an overlay hit region or widget mount.
    builder.begin_clip(bounds, None);
    builder.push_rounded_rect(bounds, theme.colors.surfaces.level3.into(), 5.0, layer + 1, None);
    PaintSink::push_border_rect(builder, bounds, theme.colors.borders.default, 1.0, layer + 2, None);
    let x = bounds.x + inset;
    let mut y = bounds.y + inset;
    let title = fit_text(text, title, HEADER, title_font, text_width);
    text.draw(&title, x, y, accent, layer + 3, builder);
    y += title_height;

    let controls = if capacity >= 3 && capacity < rows.len() { 2 } else { 0 };
    for (index, row) in rows
        .iter()
        .take(capacity.saturating_sub(controls))
        .chain(rows.iter().skip(rows.len() - controls))
        .enumerate()
    {
        let run = text.shape(row, font);
        let run = fit_text(text, run, row, font, text_width);
        let ink = if index == 0 { accent } else { foreground };
        text.draw(&run, x, y, ink, layer + 3, builder);
        y += row_height;
    }
    builder.end_clip();
}

fn panel_bounds(panel: &PanelSnapshot, width: f32, height: f32, margin: f32) -> RectF {
    let view = panel.viewport;
    let left = view.x + margin;
    let right = view.right() - margin - width;
    let top = view.y + margin;
    let bottom = view.bottom() - margin - height;
    let selected = panel.outline.and_then(|(rect, clip)| rect.intersection(&clip));
    [(right, bottom), (right, top), (left, bottom), (left, top)]
        .into_iter()
        .map(|(x, y)| RectF::new(x, y, width, height))
        .min_by(|a, b| {
            let overlap = |bounds: &RectF| selected.and_then(|rect| rect.intersection(bounds)).map_or(0.0, |rect| rect.width * rect.height);
            overlap(a).total_cmp(&overlap(b))
        })
        .expect("four panel placements")
}

fn fit_text(engine: &mut dyn TextEngine, run: GlyphRun, value: &str, font: f32, width: f32) -> GlyphRun {
    if run.width <= width {
        return run;
    }

    let stops: Vec<_> = value.char_indices().map(|(offset, _)| offset).collect();
    let prefix = |end: usize| format!("{}…", &value[..end]);
    let fits = stops.partition_point(|&offset| engine.shape(&prefix(offset), font).width <= width);
    if fits == 0 { engine.shape("", font) } else { engine.shape(&prefix(stops[fits - 1]), font) }
}

impl PanelSnapshot {
    fn rows(&self) -> Vec<Cow<'static, str>> {
        let mut rows = vec![Cow::Owned(format!(
            "{}  #{}{}",
            self.name.as_str(),
            self.target.widget_id.0,
            if self.retired { "  Retired" } else { "" }
        ))];
        let geometry = match self.rect {
            Some(rect) => format!(
                "{}  {:0.0}, {:0.0}  ·  {:0.0} × {:0.0}",
                self.parent.map_or_else(|| "Root".to_owned(), |id| format!("Parent #{}", id.0)),
                rect.x,
                rect.y,
                rect.width,
                rect.height,
            ),
            None if self.retired => "Installation ended".to_owned(),
            None => "Geometry unavailable".to_owned(),
        };
        rows.push(Cow::Owned(geometry));
        rows.push(self.property.map_or(Cow::Borrowed("Property  ·  waiting"), |(property, outcome)| {
            Cow::Owned(format!(
                "{}  ·  {}",
                property_name(property),
                match outcome {
                    PropertyOutcome::Changed => "changed",
                    PropertyOutcome::Unchanged => "unchanged",
                    PropertyOutcome::Rejected => "rejected",
                }
            ))
        }));
        rows.push(self.effects.map_or(Cow::Borrowed("Last invalidation  ·  none observed"), |effects| {
            Cow::Owned(format!("Last invalidation  ·  {}", invalidation_name(effects)))
        }));
        rows.push(self.work.map_or(Cow::Borrowed("Work  ·  none observed"), |(kind, policy, outcome)| {
            let kind = match kind {
                WorkKind::Command => "Command",
                WorkKind::ProjectOnly => "Project only",
            };
            let policy = match policy {
                WorkPolicy::Required => "required",
                WorkPolicy::Readout => "readout",
            };
            let outcome = match outcome {
                WorkOutcome::Complete => "complete",
                WorkOutcome::Refused => "refused",
            };
            Cow::Owned(format!("{kind}  ·  {policy}  ·  {outcome}"))
        }));
        rows.push(self.layout.map_or(Cow::Borrowed("Layout  ·  none delivered"), |(width, height)| {
            Cow::Owned(format!("Layout  ·  delivered {:.0} × {:.0}", f32::from_bits(width), f32::from_bits(height)))
        }));
        rows.push(if self.painted {
            Cow::Borrowed("Paint  ·  local fragment drawn")
        } else {
            Cow::Borrowed("Paint  ·  none observed")
        });
        rows.push(match (self.values, self.display) {
            (true, Some(PanelDisplay::Text(value))) => {
                let display: String = value.as_str().chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
                Cow::Owned(format!("Display  ·  {display}{}", if value.is_truncated() { "…" } else { "" }))
            }
            (true, Some(PanelDisplay::Progress(value))) => Cow::Owned(format!("Display  ·  {}", f32::from_bits(value))),
            (true, None) => Cow::Borrowed("Display  ·  unavailable"),
            (false, _) => Cow::Borrowed("Display  ·  off"),
        });
        rows.push(Cow::Owned(format!("{CLOSE_CONTROL}  ·  {HOVER_CONTROL}")));
        rows.push(Cow::Borrowed(BROWSE_CONTROL));
        rows
    }
}

fn property_name(property: InspectorProperty) -> &'static str {
    match property {
        InspectorProperty::LabelText => "Label text",
        InspectorProperty::ImageViewContent => "Image content",
        InspectorProperty::TextFieldText => "Field text",
        InspectorProperty::StatusBadgeText => "Badge text",
        InspectorProperty::ReadoutLabel => "Readout label",
        InspectorProperty::ReadoutValue => "Readout value",
        InspectorProperty::ProgressValue => "Progress value",
    }
}

fn invalidation_name(effects: InspectorInvalidation) -> &'static str {
    if effects.layout_subtree {
        "subtree layout and paint"
    } else if effects.layout && effects.paint_subtree {
        "layout and subtree paint"
    } else if effects.layout {
        "layout and paint"
    } else if effects.paint_subtree {
        "subtree paint"
    } else {
        "paint"
    }
}
