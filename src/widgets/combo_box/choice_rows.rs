//! The shared copied offer, row basis and stock painter for both choice hosts.

use super::*;

pub(crate) struct ChoiceRows {
    snapshot: OptionSnapshot,
}

impl ChoiceRows {
    pub fn copy(rows: &[ChoiceMenuRow<'_>]) -> Result<Self, ChoiceMenuError> {
        Ok(Self {
            snapshot: MenuProjection::copy(rows, usize::MAX)?,
        })
    }

    pub fn contains(&self, id: OptionId) -> bool {
        self.snapshot.items.iter().any(|(item, _)| *item == id)
    }

    pub fn navigate(&self, current: Option<OptionId>, forward: bool, bounds: Size, visible: impl Fn(RectF) -> bool) -> Option<OptionId> {
        let items = &self.snapshot.items;
        let previous = current.and_then(|id| items.iter().position(|(item, _)| *item == id));
        let start = previous.map_or(if forward { 0 } else { items.len() - 1 }, |index| {
            if forward { (index + 1) % items.len() } else { (index + items.len() - 1) % items.len() }
        });
        (0..items.len()).find_map(|step| {
            let index = if forward { (start + step) % items.len() } else { (start + items.len() - step) % items.len() };
            self.item_rect(index, bounds).filter(|row| visible(*row)).map(|_| items[index].0)
        })
    }

    fn item_rect(&self, index: usize, bounds: Size) -> Option<RectF> {
        let menu = self.snapshot.menu.as_ref()?;
        let top = menu.offset(0, menu.item_row(index));
        (bounds.width > 2.0 && top + ROW_HEIGHT <= bounds.height - 1.0).then_some(RectF::new(1.0, top, bounds.width - 2.0, ROW_HEIGHT))
    }

    pub fn row_rect(&self, id: OptionId, bounds: Size) -> Option<RectF> {
        self.item_rect(self.snapshot.items.iter().position(|(item, _)| *item == id)?, bounds)
    }

    pub fn measure(&self, cx: &mut LayoutContext) -> Size {
        let padding = cx.theme.geometry.text_field.padding_x;
        Size::new(measure(&self.snapshot, cx.text_engine, cx.theme, padding * 2.0), self.snapshot.menu.as_ref().unwrap().height(0, self.snapshot.display_len()))
    }

    pub fn hit(&self, point: (f32, f32), bounds: Size) -> Option<OptionId> {
        if point.0 < 1.0 || point.0 >= bounds.width - 1.0 || point.1 < 0.0 || point.1 >= bounds.height {
            return None;
        }
        match hit(&self.snapshot, 0, self.snapshot.display_len(), point.1, bounds.height)? {
            ChoiceDisplayRow::Item(item) => Some(self.snapshot.items[item].0),
            _ => None,
        }
    }

    pub fn paint(&self, cx: &mut PaintContext, rect: RectF, accepted: Option<OptionId>, candidate: Option<OptionId>) {
        let style = RowStyle::stock(cx.theme, cx.theme.geometry.text_field.padding_x);
        paint(&self.snapshot, cx, rect, 0, self.snapshot.display_len(), rect.right(), style, accepted, candidate, 0);
    }
}

pub(super) fn label(snapshot: &OptionSnapshot, row: usize) -> (&str, Option<&str>) {
    if let Some(menu) = &snapshot.menu {
        let slot = &menu.slots[row];
        (
            slot.item
                .map_or_else(|| slot.unavailable.as_deref().unwrap_or(""), |item| snapshot.items[item].1.as_str()),
            slot.trailing.as_deref(),
        )
    } else {
        (snapshot.items[row].1.as_str(), None)
    }
}

pub(super) fn measure(snapshot: &OptionSnapshot, text: &mut dyn TextEngine, theme: &Theme, reserve: f32) -> f32 {
    let font = theme.ui_text(theme.typography.font_size, DesktopFont::Medium);
    let detail = theme.ui_body(theme.typography.font_size);
    (0..snapshot.display_len()).fold(0.0_f32, |width, row| {
        let (label, trailing) = label(snapshot, row);
        width.max(reserve + font.measure(text, label).0 + trailing.map_or(0.0, |value| detail.measure(text, value).0 + 8.0))
    })
}

/// Layout and ink resolved once for the common row painter.
pub(super) struct RowStyle {
    left:             f32,
    right:            f32,
    selection_left:   f32,
    selection_right:  f32,
    current_check:    bool,
    cue_width:        f32,
    accepted_fill:    Option<Color>,
    accepted_primary: bool,
    candidate_fill:   Color,
    candidate_edge:   Color,
    detail_inset:     f32,
    full_rows:        bool,
}

impl RowStyle {
    pub fn stock(theme: &Theme, padding: f32) -> Self {
        let neutral = theme.desktop_button_chrome(ControlChromeState::Selected);
        Self {
            left:             padding,
            right:            padding,
            selection_left:   2.0,
            selection_right:  2.0,
            current_check:    false,
            cue_width:        3.0_f32.min((padding - 4.0).max(0.0)),
            accepted_fill:    Some(theme.colors.list.row_selected),
            accepted_primary: true,
            candidate_fill:   neutral.fill.unwrap_or(theme.colors.list.row_selected),
            candidate_edge:   neutral.border_color,
            detail_inset:     0.0,
            full_rows:        true,
        }
    }

    pub fn authored(padding: f32, content_width: f32, available_width: f32, candidate_fill: Color, candidate_edge: Color) -> Self {
        let gutter = content_width - 7.0 <= available_width - 4.0;
        Self {
            left: if gutter { 35.0 } else { padding.max(6.0) },
            right: 4.0,
            selection_left: if gutter { 23.0 } else { 1.0 },
            selection_right: 4.0,
            current_check: gutter,
            cue_width: 3.0_f32.min((padding - 2.0).max(0.0)),
            accepted_fill: None,
            accepted_primary: false,
            candidate_fill,
            candidate_edge,
            detail_inset: 3.0,
            full_rows: false,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    snapshot: &OptionSnapshot,
    cx: &mut PaintContext,
    rect: RectF,
    first: usize,
    count: usize,
    row_right: f32,
    style: RowStyle,
    accepted: Option<OptionId>,
    candidate: Option<OptionId>,
    z: u32,
) {
    let theme = cx.theme;
    let candidate = candidate.filter(|id| snapshot.items.iter().any(|(item, _)| item == id)).or(accepted);
    let left = rect.x + style.left;
    let right = row_right - style.right;
    for row in first..first + count {
        let top = rect.y + row_offset(snapshot, first, row);
        if top >= rect.bottom() || style.full_rows && top + ROW_HEIGHT > rect.bottom() - 1.0 {
            break;
        }

        if row > first && snapshot.menu.as_ref().is_some_and(|menu| menu.slots[row].separator) {
            cx.scene
                .push_rect(RectF::new(rect.x + 8.0, top - 3.0, (rect.width - 16.0).max(0.0), cx.one_px()), theme.desktop_separator(), z + 2, None);
        }
        let item = match snapshot.display_row(row) {
            Some(ChoiceDisplayRow::Item(item)) => Some(item),
            _ => None,
        };
        let id = item.map(|item| snapshot.items[item].0);
        let area = RectF::new(rect.x + style.selection_left, top, (row_right - rect.x - style.selection_left - style.selection_right).max(0.0), ROW_HEIGHT);
        if id.is_some()
            && id == accepted
            && id != candidate
            && let Some(fill) = style.accepted_fill
        {
            cx.scene.push_rect(area, fill, z + 2, None);
        }

        if id.is_some() && id == candidate {
            let radius = theme.geometry.button.radius.min(area.width * 0.5).min(ROW_HEIGHT * 0.5);
            cx.scene
                .push_rounded_rect(area, style.candidate_edge, RoundedCorners::uniform(radius), z + 2, None);
            cx.scene.push_rounded_rect(
                RectF::new(area.x + 1.0, area.y + 1.0, (area.width - 2.0).max(0.0), ROW_HEIGHT - 2.0),
                style.candidate_fill,
                RoundedCorners::uniform((radius - 1.0).max(0.0)),
                z + 3,
                None,
            );
        }

        if id.is_some() && id == accepted {
            if style.current_check {
                if let Some(check) = cx.icon_registry.get_for_size(IconId::CHECK, 14.0) {
                    cx.scene.push_icon(check, rect.x + 5.0, top + 5.0, 14.0, theme.colors.typography.primary, z + 3);
                }
            } else {
                // Equal-depth rounded candidate faces batch after rectangular fills.
                // Keep the accepted cue above that independent transient surface.
                cx.scene
                    .push_rect(RectF::new(rect.x + 2.0, top + 4.0, style.cue_width, ROW_HEIGHT - 8.0), theme.colors.typography.secondary, z + 4, None);
            }
        }

        let ink = if item.is_none() {
            theme.disabled_control_ink()
        } else if id == candidate || style.accepted_primary && id == accepted {
            theme.colors.typography.primary
        } else {
            theme.colors.typography.secondary
        };
        let (caption, trailing) = label(snapshot, row);
        let run = theme.ui_text(theme.typography.font_size, DesktopFont::Medium).shape(cx.text_engine, caption);
        let detail = trailing.map(|value| theme.ui_body(theme.typography.font_size).shape(cx.text_engine, value));
        let detail_width = detail.as_ref().map_or(0.0, |run| run.width + 8.0);
        let show_detail = left + run.width + detail_width <= right;
        let label_right = right - if show_detail { detail_width } else { 0.0 };
        let y = top + compute_control_text_baseline_y(ROW_HEIGHT, run.ascent, run.descent, theme.typography.baseline_offset) - run.ascent;
        cx.scene.begin_clip(RectF::new(left, top, (label_right - left).max(0.0), ROW_HEIGHT), None);
        cx.scene.push_text_with_backgrounds(&run, left, y, ink, vec![], z + 4, None);
        cx.scene.end_clip();
        if show_detail && let Some(run) = detail {
            let y = top + compute_control_text_baseline_y(ROW_HEIGHT, run.ascent, run.descent, theme.typography.baseline_offset) - run.ascent;
            cx.scene
                .push_text_with_backgrounds(&run, right - run.width - style.detail_inset, y, theme.colors.typography.primary, vec![], z + 4, None);
        }
    }
}

pub(super) fn row_offset(snapshot: &OptionSnapshot, first: usize, row: usize) -> f32 {
    snapshot
        .menu
        .as_ref()
        .map_or(4.0 + (row - first) as f32 * ROW_HEIGHT, |menu| menu.offset(first, row))
}

pub(super) fn hit(snapshot: &OptionSnapshot, first: usize, count: usize, y: f32, revealed_height: f32) -> Option<ChoiceDisplayRow> {
    // Binary search the prepared monotonic row starts. Dividers and padding
    // remain outside every row; a partially revealed row has no target.
    let (mut low, mut high) = (first, first + count);
    while low < high {
        let mid = low + (high - low) / 2;
        if row_offset(snapshot, first, mid) <= y {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    let row = low.checked_sub(1)?;
    if row < first {
        return None;
    }
    let top = row_offset(snapshot, first, row);
    (y < top + ROW_HEIGHT && top + ROW_HEIGHT <= revealed_height - 1.0)
        .then(|| snapshot.display_row(row))
        .flatten()
}
