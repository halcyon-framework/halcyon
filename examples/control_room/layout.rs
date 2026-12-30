//! Application layout only. Every control retains its ordinary layout, input and paint owner.

mod caption_columns;
mod editor_parts;

use halcyon::{
    core::{
        composition::{mount, widget},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    utils::id::WidgetInternalId,
};

#[derive(Clone, Copy)]
pub(super) enum Surface {
    None,
    /// An ordinary composite paints this allocation, including its row states.
    Resident,
    Workspace,
    Chrome,
    Pane,
    Header,
    Menu,
    Band,
    Well,
    Field,
    Button,
    Warning,
    Critical,
    Focus,
    Selected,
    TableRow,
    TableEven,
    CriticalSolid,
}

impl Surface {
    pub fn color(self, theme: &halcyon::core::theme::Theme) -> Option<halcyon::core::paint::Color> {
        Some(match self {
            Self::None | Self::Resident => return None,
            Self::Workspace => theme.colors.surfaces.base0,
            Self::Chrome => theme.colors.surfaces.chrome,
            Self::Pane => theme.colors.surfaces.level1,
            Self::Header => theme.colors.surfaces.level3,
            Self::Band => theme.colors.surfaces.level2,
            Self::Well => theme.colors.surfaces.content,
            Self::Field => theme.colors.combo_box_input.browsing,
            Self::Button => theme.colors.controls.background,
            Self::Warning => halcyon::core::paint::Color::from_hex(if theme.is_dark() { 0x45381c } else { 0xf5e7bf }),
            Self::Menu => halcyon::core::paint::Color::from_hex(if theme.is_dark() { 0x2e3033 } else { 0xf5f5f5 }),
            Self::Critical => theme.colors.semantic.error.with_alpha(0.16),
            Self::Focus => theme.colors.borders.focus,
            Self::Selected => theme.colors.list.row_selected,
            Self::TableRow => theme.colors.list.row_background,
            Self::TableEven => theme.colors.list.row_background_alt,
            Self::CriticalSolid => theme.colors.semantic.error,
        })
    }
}

#[derive(Clone, Copy)]
pub(super) enum Fit {
    Fill,
    /// A measured multi-row frame keeps its authored content height.
    FixedHeight,
    /// A comparative assembly keeps its measured face and surrounding outsets.
    Rigid,
    Control,
    /// Reserve the actual caption's natural width before giving space to fields.
    Action,
    Choice,
    Caption,
    /// Keep a compact control's width while the surrounding row gains space.
    Compact,
    Center,
    Density(halcyon::core::theme::DensityMode),
}

#[derive(Clone, Copy)]
pub(super) struct Placement {
    pub rect: RectF,
    pub fit:  Fit,
}

/// A board's measured grid is also the only source of its child hit allocations.
pub(super) struct Grid {
    id:             WidgetInternalId,
    design:         Size,
    surface:        Surface,
    scroll_content: bool,
    minimum:        Size,
    cells:          Vec<Placement>,
    caption_groups: Vec<caption_columns::CaptionGroup>,
    caption_seeds:  Vec<caption_columns::CaptionSeed>,
    seams:          Vec<(f32, f32, f32, f32)>,
    background:     Vec<RectF>,
    resolved_seams: Vec<RectF>,
    fixed_columns:  bool,
    editor_width:   bool,
    fixed_rows:     bool,
    size:           Size,
    pub selected:   bool,
    pub visible:    bool,
    pub framed:     bool,
    pub signal:     Option<halcyon::engines::cell_source::Severity>,
}

impl Grid {
    pub fn column_placements(&mut self, columns: &[(f32, f32)], height: f32) {
        assert_eq!(self.cells.len(), columns.len());
        for (cell, &(x, width)) in self.cells.iter_mut().zip(columns) {
            cell.rect = RectF::new(x, 0.0, width, height);
        }
    }

    pub fn surface(&mut self, surface: Surface) {
        self.surface = surface;
    }

    pub fn new(width: f32, height: f32, surface: Surface) -> Self {
        Self {
            id: WidgetInternalId::new(),
            design: Size::new(width, height),
            surface,
            scroll_content: false,
            minimum: Size::zero(),
            cells: Vec::new(),
            caption_groups: Vec::new(),
            caption_seeds: Vec::new(),
            seams: Vec::new(),
            background: Vec::new(),
            resolved_seams: Vec::new(),
            fixed_columns: false,
            editor_width: false,
            fixed_rows: false,
            size: Size::zero(),
            selected: false,
            visible: true,
            framed: false,
            signal: None,
        }
    }

    pub fn board() -> Self {
        Self::viewport(Size::new(1920.0, 1016.0), Size::new(1200.0, 768.0), Surface::Pane)
    }

    pub fn viewport(design: Size, minimum: Size, surface: Surface) -> Self {
        let mut grid = Self::new(design.width, design.height, surface);
        grid.scroll_content = true;
        grid.minimum = minimum;
        grid
    }

    fn row_spans(&self, tree: &WidgetTree, children: &[NodeId]) -> Vec<(f32, f32)> {
        let mut spans = Vec::new();
        if self.framed {
            spans.extend([(0.0, 1.0), (self.design.height - 1.0, self.design.height)]);
        }
        for (&child, cell) in children.iter().zip(&self.cells) {
            if cell.rect.height > 0.0 && (cell.rect.height <= 40.0 || matches!(cell.fit, Fit::FixedHeight | Fit::Rigid)) {
                spans.push((cell.rect.y.max(0.0), cell.rect.bottom().min(self.design.height)));
            } else if let Some(minimum) = minimum_grid_height(tree, child) {
                spans.push((cell.rect.y, cell.rect.y + minimum));
            }
        }
        spans
    }
}

// Occupied rows keep their real height through nested application groups.
// ScrollArea and data widgets stop this walk and retain their own overflow.
fn minimum_grid_height(tree: &WidgetTree, node: NodeId) -> Option<f32> {
    let widget = tree.node(node)?.widget();
    let children = tree.children(node);
    if widget.as_any().is::<Slot>() {
        return children.first().and_then(|&child| minimum_grid_height(tree, child));
    }
    let grid = widget.as_any().downcast_ref::<Grid>()?;
    if !grid.visible {
        return None;
    }
    let spans = grid.row_spans(tree, &children);
    Some(AxisSpace::new(grid.design.height, grid.design.height, spans).minimum)
}

/// Shared row boundaries preserve occupied control/band heights. Only the free
/// intervals absorb a resize; dense contiguous data rows therefore stay dense.
struct AxisSpace {
    occupied:   Vec<(f32, f32)>,
    free_scale: f32,
    minimum:    f32,
}

impl AxisSpace {
    fn new(extent: f32, available: f32, mut spans: Vec<(f32, f32)>) -> Self {
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut occupied: Vec<(f32, f32)> = Vec::new();
        for (top, bottom) in spans {
            if let Some(last) = occupied.last_mut().filter(|last| top <= last.1) {
                last.1 = last.1.max(bottom);
            } else {
                occupied.push((top, bottom));
            }
        }

        let minimum = occupied.iter().map(|(top, bottom)| bottom - top).sum::<f32>();
        let free = (extent - minimum).max(0.0);
        let free_scale = if free > 0.0 { (available - minimum).max(0.0) / free } else { 1.0 };
        Self { occupied, free_scale, minimum }
    }

    fn position(&self, y: f32) -> f32 {
        let fixed: f32 = self.occupied.iter().map(|(top, bottom)| (y - top).clamp(0.0, bottom - top)).sum();
        fixed + (y - fixed) * self.free_scale
    }
}

impl WidgetDowncast for Grid {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Grid {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn focus_branch_visible(&self) -> bool {
        self.visible
    }

    fn needs_viewport_constraint(&self) -> bool {
        self.scroll_content
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert_eq!(children.len(), self.cells.len(), "the board owns one placement per installed child");
        if !self.visible || constraints.max_width <= 0.0 || constraints.max_height <= 0.0 {
            for &child in children {
                cx.layout_child(child, Constraints::tight(Size::zero()));
                cx.set_child_rect(child, RectF::new(0.0, 0.0, 0.0, 0.0));
            }

            self.size = Size::zero();
            self.background.clear();
            self.resolved_seams.clear();
            return LayoutResult::fit(Size::zero());
        }

        let natural = if self.scroll_content {
            Size::new(
                if constraints.max_width.is_finite() { constraints.max_width } else { self.design.width },
                if constraints.max_height.is_finite() { constraints.max_height } else { self.design.height },
            )
        } else {
            let width = if (self.editor_width || !self.caption_groups.is_empty()) && constraints.max_width.is_finite() {
                constraints.max_width
            } else {
                self.design.width
            };
            Size::new(width, self.design.height)
        };
        let size = constraints.constrain(natural);
        // The reference is not a minimum. Only genuinely constrained windows
        // overflow through the existing ScrollArea, with the same retained tree.
        let content = if self.scroll_content {
            Size::new(size.width.max(self.minimum.width), size.height.max(self.minimum.height))
        } else {
            size
        };
        let row_spans = self.row_spans(cx.tree, children);
        let rows = AxisSpace::new(self.design.height, if self.fixed_rows { self.design.height } else { content.height }, row_spans);
        for seed in &mut self.caption_seeds {
            let width = seed
                .labels
                .iter_mut()
                .map(|label| label.layout(cx, Constraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY), &[]).size.width)
                .fold(0.0_f32, f32::max);
            seed.width.set(width);
        }
        for group in &mut self.caption_groups {
            group.measure(cx, children, &self.cells);
        }
        let mut caption_spans = Vec::new();
        if self.framed {
            caption_spans.extend([(0.0, 1.0), (self.design.width - 1.0, self.design.width)]);
        }
        for group in &self.caption_groups {
            group.fixed_spans(self.design.width, &mut caption_spans);
        }
        let mut action_spans = Vec::new();
        for (index, (&child, cell)) in children.iter().zip(&self.cells).enumerate() {
            if self.editor_width || self.caption_groups.iter().any(|group| group.contains(cell)) {
                continue;
            }
            if matches!(cell.fit, Fit::Action | Fit::Choice | Fit::Caption) {
                // ComboBox deliberately fills a finite upper bound. Ask for
                // its real intrinsic width before reserving this row's space.
                let natural = cx.layout_child(child, Constraints::new(0.0, f32::INFINITY, 0.0, cx.theme.geometry.text_field.height));
                let width = natural.width.min(cell.rect.width);
                if matches!(cell.fit, Fit::Caption) {
                    caption_spans.push((cell.rect.x, cell.rect.x + width));
                } else {
                    action_spans.push((index, (cell.rect.right() - width, cell.rect.right())));
                }
            }
        }

        // A form's leading column is shared. Action/choice reserves belong to
        // their own row: combining unrelated rows can consume the whole pane.
        let leading = self
            .cells
            .iter()
            .filter(|cell| matches!(cell.fit, Fit::Control | Fit::Action | Fit::Choice))
            .map(|cell| cell.rect.x)
            .min_by(f32::total_cmp);
        if let Some(leading) = leading.filter(|&x| self.caption_groups.is_empty() && caption_spans.iter().any(|&(left, _)| left < x)) {
            caption_spans.push((0.0, leading));
        }
        let width = if self.fixed_columns { self.design.width } else { content.width };
        let columns = AxisSpace::new(self.design.width, width, caption_spans.clone());
        let row_axes: Vec<_> = self
            .cells
            .iter()
            .map(|cell| {
                let mut spans = caption_spans.clone();
                spans.extend(action_spans.iter().filter_map(|&(index, span)| {
                    let action = self.cells[index].rect;
                    (action.y < cell.rect.bottom() && action.bottom() > cell.rect.y).then_some(span)
                }));
                AxisSpace::new(self.design.width, width, spans)
            })
            .collect();
        let minimum_width = row_axes.iter().map(|axis| axis.minimum).fold(columns.minimum, f32::max);
        let content = Size::new(content.width.max(minimum_width), content.height.max(rows.minimum));
        // A rigid single row has no elastic gap. Center its coordinate band in
        // the allocation before ordinary controls resolve their density height.
        let row_origin = if self.design.height <= 40.0 && rows.minimum >= self.design.height {
            (size.height - self.design.height) * 0.5
        } else {
            0.0
        };
        for ((&child, cell), row_columns) in children.iter().zip(&self.cells).zip(&row_axes) {
            let top = row_origin + rows.position(cell.rect.y);
            let left = row_columns.position(cell.rect.x);
            let mut rect =
                RectF::new(left, top, row_columns.position(cell.rect.right()) - left, rows.position(cell.rect.bottom()) - rows.position(cell.rect.y));
            if let Some((left, width)) = self.caption_groups.iter().find_map(|group| group.resolve(cell, &columns)) {
                rect.x = left;
                rect.width = width;
            }
            match cell.fit {
                Fit::Rigid => {
                    rect.width = cell.rect.width;
                    rect.height = cell.rect.height;
                    cx.layout_child(child, Constraints::tight(Size::new(rect.width, rect.height)));
                }

                Fit::Fill | Fit::FixedHeight => {
                    cx.layout_child(child, Constraints::tight(Size::new(rect.width, rect.height)));
                }

                Fit::Control | Fit::Compact | Fit::Action | Fit::Choice => {
                    let height = cx.theme.geometry.text_field.height;
                    if matches!(cell.fit, Fit::Compact) {
                        let next = self
                            .cells
                            .iter()
                            .filter(|next| next.rect.x > cell.rect.x && next.rect.y < cell.rect.bottom() && next.rect.bottom() > cell.rect.y)
                            .map(|next| next.rect.x)
                            .min_by(f32::total_cmp);
                        let available = next.map_or(content.width - rect.x, |x| row_columns.position(x) - rect.x - 6.0);
                        rect.width = cell.rect.width.min(available.max(0.0));
                    }

                    rect.y += (rect.height - height) * 0.5;
                    rect.height = height;
                    cx.layout_child(child, Constraints::tight(Size::new(rect.width, rect.height)));
                }

                Fit::Density(density) => {
                    let height = halcyon::core::theme::Theme::dark_with_density(density).geometry.text_field.height;
                    rect.height = height;
                    cx.layout_child(child, Constraints::tight(Size::new(rect.width, height)));
                }

                Fit::Center | Fit::Caption => {
                    let measured = cx.layout_child(child, Constraints::new(rect.width, rect.width, 0.0, rect.height));
                    rect.y += (rect.height - measured.height).max(0.0) * 0.5;
                    rect.height = measured.height.min(rect.height);
                }
            }

            cx.set_child_rect(child, rect);
        }

        self.size = content;
        self.resolved_seams = self
            .seams
            .iter()
            .map(|&(x, y, width, height)| {
                RectF::new(
                    columns.position(x),
                    row_origin + rows.position(y),
                    if width == 1.0 { 1.0 } else { columns.position(x + width) - columns.position(x) },
                    if height == 1.0 { 1.0 } else { rows.position(y + height) - rows.position(y) },
                )
            })
            .collect();
        // Equal scalar layers do not order overlapping ancestor/child fills.
        // These application surfaces therefore own disjoint background regions.
        // Use the very same laid-out rectangles as their hit/clip allocations.
        self.background = vec![RectF::new(0.0, 0.0, content.width, content.height)];
        let mut pending: Vec<_> = children.iter().map(|&child| (child, 0.0, 0.0)).collect();
        while let Some((child, x, y)) = pending.pop() {
            let Some(rect) = cx.tree.get_rect(child) else { continue };
            let rect = RectF::new(x + rect.x, y + rect.y, rect.width, rect.height);
            if rect.width <= 0.0 || rect.height <= 0.0 {
                continue;
            }

            let opaque = cx
                .tree
                .node(child)
                .and_then(|node| node.widget().as_any().downcast_ref::<Grid>())
                .is_some_and(|grid| !matches!(grid.surface, Surface::None));
            if opaque {
                self.background = self.background.drain(..).flat_map(|region| subtract(region, rect)).collect();
            } else {
                pending.extend(cx.tree.children(child).into_iter().map(|child| (child, rect.x, rect.y)));
            }
        }

        LayoutResult::new(size, content)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if !self.visible || rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }

        if let Some(color) = self.surface.color(cx.theme) {
            // An authored inset marks the field, above its ordinary surface;
            // the other grid fills remain disjoint background regions.
            let layer = if matches!(self.surface, Surface::Focus) { halcyon::core::paint::LAYER_CONTENT + 1 } else { 0 };
            for region in &self.background {
                cx.scene
                    .push_rect(RectF::new(rect.x + region.x, rect.y + region.y, region.width, region.height), color, layer, None);
            }
        }

        for seam in &self.resolved_seams {
            cx.scene
                .push_rect(RectF::new(rect.x + seam.x, rect.y + seam.y, seam.width, seam.height), cx.theme.colors.borders.subtle, 1, None);
        }

        if self.selected {
            cx.scene
                .push_rect(RectF::new(rect.x, rect.y, 3.0, rect.height), cx.theme.colors.typography.primary, 3, None);
        }

        if self.framed {
            cx.scene.push_border_rect(rect, cx.theme.colors.borders.strong, 1.0, 1, None);
        }

        if let Some(severity) = self.signal {
            let ink = match severity {
                halcyon::engines::cell_source::Severity::Error => cx.theme.colors.semantic.error,
                halcyon::engines::cell_source::Severity::Warning => cx.theme.colors.semantic.warning,
                _ => cx.theme.colors.semantic.info,
            };
            cx.scene.push_rect(RectF::new(rect.x, rect.y, 3.0, rect.height), ink, 2, None);
        }
    }

    fn clip_bounds(&self) -> Option<RectF> {
        Some(RectF::new(0.0, 0.0, self.size.width, self.size.height))
    }

    fn debug_type_name(&self) -> &'static str {
        "ControlRoomGrid"
    }
}

fn subtract(region: RectF, cut: RectF) -> Vec<RectF> {
    let Some(overlap) = region.intersection(&cut) else { return vec![region] };
    [
        RectF::new(region.x, region.y, region.width, overlap.y - region.y),
        RectF::new(region.x, overlap.bottom(), region.width, region.bottom() - overlap.bottom()),
        RectF::new(region.x, overlap.y, overlap.x - region.x, overlap.height),
        RectF::new(overlap.right(), overlap.y, region.right() - overlap.right(), overlap.height),
    ]
    .into_iter()
    .filter(|rect| rect.width > 0.0 && rect.height > 0.0)
    .collect()
}

pub(super) struct GridBuilder<'a> {
    pub tree: &'a mut WidgetTree,
    pub root: NodeId,
    handle:   WidgetHandle<Grid>,
    cells:    Vec<Placement>,
    seams:    Vec<(f32, f32, f32, f32)>,
    offset:   (f32, f32),
}

impl<'a> GridBuilder<'a> {
    #[cfg(test)]
    pub fn board(tree: &'a mut WidgetTree, parent: NodeId) -> Self {
        let handle = mount(tree, parent, widget(Grid::board()).capture()).expect("Control Room board installation");
        Self::from_handle(tree, handle)
    }

    pub fn new(tree: &'a mut WidgetTree, parent: NodeId, width: f32, height: f32, surface: Surface) -> Self {
        let handle = mount(tree, parent, widget(Grid::new(width, height, surface)).capture()).expect("Control Room grid installation");
        Self::from_handle(tree, handle)
    }

    pub fn from_handle(tree: &'a mut WidgetTree, handle: WidgetHandle<Grid>) -> Self {
        let root = tree.resolve_widget(&handle).expect("new grid identity");
        Self {
            tree,
            root,
            handle,
            cells: Vec::new(),
            seams: Vec::new(),
            offset: (0.0, 0.0),
        }
    }

    pub fn with_offset(mut self, x: f32, y: f32) -> Self {
        self.offset = (x, y);
        self
    }

    pub fn fixed_columns(&mut self) {
        self.tree
            .update_widget(&self.handle, |grid, effects| {
                grid.fixed_columns = true;
                effects.invalidate_layout();
            })
            .expect("compact control group");
    }

    /// An already bounded editor row gives its free width to the actual child,
    /// rather than reserving a second intrinsic choice width inside its slot.
    pub fn fill_editor_width(&mut self) {
        self.tree
            .update_widget(&self.handle, |grid, effects| {
                grid.editor_width = true;
                effects.invalidate_layout();
            })
            .expect("bounded editor width");
    }

    /// Resolve a retained group's complete caption set before its child forms.
    pub fn caption_track(&mut self, labels: &[&str], size: f32) -> std::rc::Rc<std::cell::Cell<f32>> {
        let width = std::rc::Rc::new(std::cell::Cell::new(0.0));
        let seed = caption_columns::CaptionSeed {
            labels: labels.iter().map(|text| halcyon::widgets::label::Label::new(*text).with_size(size)).collect(),
            width:  width.clone(),
        };
        self.tree
            .update_widget(&self.handle, |grid, effects| {
                grid.caption_seeds.push(seed);
                effects.invalidate_layout();
            })
            .expect("group caption measurements");
        width
    }

    pub fn caption_columns(&mut self, columns: &[(RectF, f32)]) {
        self.install_caption_columns(columns, None);
    }

    pub fn shared_caption_columns(&mut self, columns: &[(RectF, f32)], width: std::rc::Rc<std::cell::Cell<f32>>) {
        self.install_caption_columns(columns, Some(width));
    }

    fn install_caption_columns(&mut self, columns: &[(RectF, f32)], shared: Option<std::rc::Rc<std::cell::Cell<f32>>>) {
        let columns = columns
            .iter()
            .map(|&(bounds, split)| (bounds.translate(self.offset.0, self.offset.1), split + self.offset.0))
            .collect();
        self.tree
            .update_widget(&self.handle, |grid, effects| {
                grid.caption_groups.push(caption_columns::CaptionGroup { columns, shared, width: 0.0 });
                effects.invalidate_layout();
            })
            .expect("one shared form column transform");
    }

    /// Preserve a dense specimen's rows; its ordinary ScrollArea owns shortage.
    pub fn fixed_rows(&mut self) {
        self.tree
            .update_widget(&self.handle, |grid, effects| {
                grid.fixed_rows = true;
                grid.minimum.height = grid.design.height;
                effects.invalidate_layout();
            })
            .expect("rigid comparative rows");
    }

    pub fn rigid(&mut self, bounds: RectF, surface: Surface) -> GridBuilder<'_> {
        let parent = self.reserve(bounds, Fit::Rigid);
        GridBuilder::new(self.tree, parent, bounds.width, bounds.height, surface)
    }

    /// Keep a dense comparative component readable inside its own ordinary
    /// horizontal viewport, without imposing its natural width on the board.
    pub fn scrolling(&mut self, bounds: RectF, minimum_width: f32, surface: Surface) -> GridBuilder<'_> {
        let parent = self.reserve(bounds, Fit::Fill);
        Self::scrolling_child(self.tree, parent, bounds.width, bounds.height, minimum_width, surface)
    }

    pub fn scrolling_child(tree: &mut WidgetTree, parent: NodeId, width: f32, height: f32, minimum_width: f32, surface: Surface) -> GridBuilder<'_> {
        let content = mount(
            tree,
            parent,
            halcyon::core::composition::scroll_area(widget(Grid::viewport(Size::new(width, height), Size::new(minimum_width, 0.0), surface)).capture())
                .with_horizontal_scrollbar(true),
        )
        .expect("bounded comparative viewport");
        GridBuilder::from_handle(tree, content)
    }

    pub fn add<W: Widget>(&mut self, mut rect: RectF, fit: Fit, value: W) -> WidgetHandle<W> {
        let handle = mount(self.tree, self.root, widget(value).capture()).expect("Control Room widget installation");
        rect.x += self.offset.0;
        rect.y += self.offset.1;
        self.cells.push(Placement { rect, fit });
        handle
    }

    pub fn reserve(&mut self, rect: RectF, fit: Fit) -> NodeId {
        let handle = self.add(rect, fit, Slot::new());
        self.tree.resolve_widget(&handle).expect("new child slot")
    }

    pub fn trailing_editor(&mut self, bounds: RectF, widths: &[Option<f32>], suffix: halcyon::widgets::label::Label) -> Vec<NodeId> {
        let handle = self.add(bounds, Fit::Fill, editor_parts::EditorParts::new(widths));
        let parent = self.tree.resolve_widget(&handle).expect("retained editor parts");
        let mut slots = Vec::new();
        for _ in widths {
            let slot = mount(self.tree, parent, widget(Slot::new()).capture()).expect("editor part allocation");
            slots.push(self.tree.resolve_widget(&slot).expect("editor part identity"));
        }
        mount(self.tree, parent, widget(suffix)).expect("measured passive suffix");
        slots
    }

    pub fn seam(&mut self, x: f32, y: f32, width: f32, height: f32) {
        self.seams.push((x + self.offset.0, y + self.offset.1, width, height));
    }

    pub fn frame(&mut self) {
        self.tree
            .update_widget(&self.handle, |grid, effects| {
                grid.framed = true;
                effects.invalidate_paint();
            })
            .expect("specimen frame");
    }

    pub fn signal(&mut self, severity: halcyon::engines::cell_source::Severity) {
        self.tree
            .update_widget(&self.handle, |grid, effects| {
                grid.signal = Some(severity);
                effects.invalidate_paint();
            })
            .expect("sample notice cue");
    }

    pub fn finish(self) -> WidgetHandle<Grid> {
        self.tree
            .update_widget(&self.handle, |grid, effects| {
                grid.cells = self.cells;
                grid.seams = self.seams;
                effects.invalidate_layout();
            })
            .expect("new grid qualification");
        self.handle
    }
}

/// A passive single-child allocation. An empty Flex is itself a hit target;
/// using one as an underlay could intercept a later header command.
pub(super) struct Slot {
    id:               WidgetInternalId,
    size:             Size,
    focus_visibility: Option<Box<dyn Fn() -> bool>>,
}

impl Slot {
    pub fn new() -> Self {
        Self {
            id:               WidgetInternalId::new(),
            size:             Size::zero(),
            focus_visibility: None,
        }
    }

    pub fn with_focus_visibility(mut self, read: impl Fn() -> bool + 'static) -> Self {
        self.focus_visibility = Some(Box::new(read));
        self
    }
}

impl WidgetDowncast for Slot {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Slot {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn focus_branch_visible(&self) -> bool {
        self.focus_visibility.as_ref().is_none_or(|read| read())
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert_eq!(children.len(), 1, "one installed child per application slot");
        let size = cx.layout_child(children[0], constraints);
        self.size = if constraints.max_width <= 0.0 || constraints.max_height <= 0.0 { Size::zero() } else { size };
        cx.set_child_rect(children[0], RectF::new(0.0, 0.0, self.size.width, self.size.height));
        LayoutResult::new(
            self.size,
            if self.size.width > 0.0 && self.size.height > 0.0 {
                cx.tree.get_content_size(children[0]).unwrap_or(size)
            } else {
                Size::zero()
            },
        )
    }

    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}

    fn clip_bounds(&self) -> Option<RectF> {
        (self.size.width <= 0.0 || self.size.height <= 0.0).then_some(RectF::zero())
    }
}

pub(super) struct Shell {
    id:   WidgetInternalId,
    size: Size,
}

impl Shell {
    pub fn new() -> Self {
        Self {
            id:   WidgetInternalId::new(),
            size: Size::zero(),
        }
    }
}

impl WidgetDowncast for Shell {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Shell {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert_eq!(children.len(), 3, "title, content viewport and footer");
        let size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        let content_height = (size.height - 64.0).max(0.0);
        for (&child, rect) in children.iter().zip([
            RectF::new(0.0, 0.0, size.width, 40.0),
            RectF::new(0.0, 40.0, size.width, content_height),
            RectF::new(0.0, size.height - 24.0, size.width, 24.0),
        ]) {
            cx.layout_child(child, Constraints::tight(Size::new(rect.width, rect.height)));
            cx.set_child_rect(child, rect);
        }

        self.size = size;
        LayoutResult::fit(size)
    }

    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
    fn clip_bounds(&self) -> Option<RectF> {
        Some(RectF::new(0.0, 0.0, self.size.width, self.size.height))
    }

    fn debug_type_name(&self) -> &'static str {
        "ControlRoomShell"
    }
}
