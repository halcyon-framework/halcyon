//! RFC-HAL-276: TagInput — Tag Selection Widget
//!
//! Toggle-based selection of multiple items from a filterable popup list.
//! Closed state displays chips (or count badge / summary). Popup stays open
//! while toggling items — commit on close (Enter / click-outside / Tab).
//!
//! NOT a ComboBox mode — separate widget with different selection semantics.

use std::cell::Cell;
use std::collections::HashSet;

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{Point, RectF, Size};
use crate::core::paint::{LAYER_CONTENT, LAYER_OVERLAY, RoundedCorners, TextBackgroundSpan};
use crate::core::style::{BorderStyle, DecorationStack, DecorationState};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, OverlayHitRegion};
use crate::utils::id::TreeWidgetId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::scrollbar::ScrollbarV;
use crate::widgets::text_field::TextField;

// Popup geometry constants.
const ROW_HEIGHT: f32 = 24.0;
const FILTER_ROW_HEIGHT: f32 = 28.0;
const POPUP_TEXT_LAYER: u32 = LAYER_OVERLAY + 2;

// ─────────────────────────────────────────────────────────────────────────────
// Types
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct TagItem {
    pub id: u64,
    pub label: String,
    pub group: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagInputPolicy {
    #[default]
    Full,
    ToggleOnly,
    Locked,
    ReadOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagDisplayMode {
    #[default]
    Chips,
    CountBadge,
    Summary,
}

/// RFC-HAL-276A §14: Controls whether users can create new tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagCreationMode {
    /// Selection from predefined items only. Default. Current behavior.
    #[default]
    SelectOnly,
    /// Free-form text input only. No popup, no predefined list.
    FreeFormOnly,
    /// Hybrid: filter predefined items AND create new tags from unmatched text.
    Hybrid,
}

/// RFC-HAL-276A §15: A selected tag — predefined item or user-created.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TagEntry {
    /// Selected from the predefined item list.
    Item(u64),
    /// User-created free-form tag.
    Custom(String),
}

/// RFC-HAL-276A §17: Which keys trigger tag creation.
#[derive(Debug, Clone, Copy)]
pub struct TagTriggerKeys {
    pub enter: bool,
    pub comma: bool,
    pub tab: bool,
}

impl Default for TagTriggerKeys {
    fn default() -> Self {
        Self {
            enter: true,
            comma: false,
            tab: false,
        }
    }
}

/// Internal keyboard routing zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InternalZone {
    /// Inline text input after chips. Default for Hybrid/FreeFormOnly.
    Inline,
    /// Popup list navigation. Arrow keys move, Space toggles, `f` → Filter.
    List,
    /// Popup filter. Typing filters items, Down/Up → List, Escape → List.
    Filter,
}

/// Cached chip rect for hit-testing × buttons.
#[derive(Debug, Clone)]
struct ChipRect {
    entry: TagEntry,
    close_rect: RectF,
}

// ─────────────────────────────────────────────────────────────────────────────
// Widget
// ─────────────────────────────────────────────────────────────────────────────

pub struct TagInput {
    id: WidgetInternalId,
    items: Vec<TagItem>,
    // Committed selection (the "real" value)
    committed_set: HashSet<TagEntry>,
    committed_order: Vec<TagEntry>,
    // Working selection (diverges during popup open)
    working_set: HashSet<TagEntry>,
    working_order: Vec<TagEntry>,
    // Filter
    filter_field: TextField,
    filtered_ids: Vec<u64>,
    // Popup state
    popup_open: bool,
    highlighted_index: Option<usize>, // index into filtered_ids
    popup_scroll_row: usize,
    // Config
    display_mode: TagDisplayMode,
    policy: TagInputPolicy,
    max_selections: Option<usize>,
    placeholder: String,
    // Widget state
    focused: bool,
    in_capture: bool,
    active_zone: InternalZone,
    // RFC-HAL-276A
    tag_creation_mode: TagCreationMode,
    trigger_keys: TagTriggerKeys,
    tag_validator: Option<fn(&str) -> bool>,
    allow_duplicate_tags: bool,
    // Callbacks
    on_change: Option<Box<dyn FnMut(&[TagEntry])>>,
    // Cached layout
    control_height: f32,
    last_layout_width: f32,
    affordance_width: f32,
    // Scrollbar
    scrollbar_v: ScrollbarV,
    // Chip rects for × hit-testing (rebuilt each paint)
    chip_rects: Cell<Vec<ChipRect>>,
    /// Inline text field for FreeFormOnly mode.
    inline_input: TextField,
}

impl TagInput {
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            items: Vec::new(),
            committed_set: HashSet::new(),
            committed_order: Vec::new(),
            working_set: HashSet::new(),
            working_order: Vec::new(),
            filter_field: {
                let mut tf = TextField::new().with_placeholder("Type to filter...");
                tf.set_embedded(true);
                tf
            },
            filtered_ids: Vec::new(),
            popup_open: false,
            highlighted_index: None,
            popup_scroll_row: 0,
            display_mode: TagDisplayMode::default(),
            policy: TagInputPolicy::default(),
            max_selections: None,
            placeholder: String::new(),
            focused: false,
            in_capture: false,
            active_zone: InternalZone::Inline,
            tag_creation_mode: TagCreationMode::SelectOnly,
            trigger_keys: TagTriggerKeys::default(),
            tag_validator: None,
            allow_duplicate_tags: false,
            on_change: None,
            control_height: 0.0,
            last_layout_width: 0.0,
            affordance_width: 20.0,
            scrollbar_v: ScrollbarV::new(),
            chip_rects: Cell::new(Vec::new()),
            inline_input: Self::make_inline_input(),
        }
    }

    // ── Builders ──

    pub fn with_items(mut self, items: Vec<TagItem>) -> Self {
        self.items = items;
        self.refilter();
        self
    }

    pub fn with_selection(mut self, ids: &[u64]) -> Self {
        self.committed_set.clear();
        self.committed_order.clear();
        for &id in ids {
            let entry = TagEntry::Item(id);
            if self.items.iter().any(|it| it.id == id) && self.committed_set.insert(entry.clone()) {
                self.committed_order.push(entry);
            }
        }
        self.working_set = self.committed_set.clone();
        self.working_order = self.committed_order.clone();
        self
    }

    pub fn with_policy(mut self, policy: TagInputPolicy) -> Self {
        self.policy = policy;
        self
    }

    pub fn with_display_mode(mut self, mode: TagDisplayMode) -> Self {
        self.display_mode = mode;
        self
    }

    pub fn with_max_selections(mut self, max: usize) -> Self {
        self.max_selections = Some(max);
        self
    }

    pub fn with_placeholder(mut self, text: &str) -> Self {
        self.placeholder = text.to_string();
        self
    }

    pub fn on_change(mut self, cb: impl FnMut(&[TagEntry]) + 'static) -> Self {
        self.on_change = Some(Box::new(cb));
        self
    }

    pub fn with_tag_creation(mut self, mode: TagCreationMode) -> Self {
        self.tag_creation_mode = mode;
        self
    }

    pub fn with_trigger_keys(mut self, keys: TagTriggerKeys) -> Self {
        self.trigger_keys = keys;
        self
    }

    pub fn with_tag_validator(mut self, f: fn(&str) -> bool) -> Self {
        self.tag_validator = Some(f);
        self
    }

    pub fn with_allow_duplicate_tags(mut self, allow: bool) -> Self {
        self.allow_duplicate_tags = allow;
        self
    }

    // ── Setters ──

    pub fn set_items(&mut self, items: Vec<TagItem>) {
        self.items = items;
        self.refilter();
    }

    pub fn set_policy(&mut self, policy: TagInputPolicy) {
        self.policy = policy;
        self.popup_open = false;
        self.filter_field = Self::make_filter_field();
        self.refilter();
    }

    // ── Selection API ──

    pub fn committed_ids(&self) -> Vec<u64> {
        self.committed_order
            .iter()
            .filter_map(|e| {
                if let TagEntry::Item(id) = e {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn committed_entries(&self) -> &[TagEntry] {
        &self.committed_order
    }

    // ── Internal ──

    fn make_inline_input() -> TextField {
        let mut tf = TextField::new().with_placeholder("Add tag...");
        tf.set_embedded(true);
        tf
    }

    fn make_filter_field() -> TextField {
        let mut tf = TextField::new().with_placeholder("Type to filter...");
        tf.set_embedded(true);
        tf
    }

    fn refilter(&mut self) {
        let query = self.filter_field.text().to_lowercase();
        self.filtered_ids = if query.is_empty() {
            self.items.iter().map(|i| i.id).collect()
        } else {
            self.items
                .iter()
                .filter(|i| i.label.to_lowercase().contains(&query))
                .map(|i| i.id)
                .collect()
        };
        // Clamp highlighted_index
        if let Some(idx) = self.highlighted_index {
            if idx >= self.filtered_ids.len() {
                self.highlighted_index = if self.filtered_ids.is_empty() {
                    None
                } else {
                    Some(self.filtered_ids.len() - 1)
                };
            }
        }
        // Clamp scroll
        let max_scroll = self.max_scroll_row();
        if self.popup_scroll_row > max_scroll {
            self.popup_scroll_row = max_scroll;
        }
    }

    fn refilter_from_field(&mut self) {
        let query = self.filter_field.text().to_lowercase();
        self.filtered_ids = if query.is_empty() {
            self.items.iter().map(|i| i.id).collect()
        } else {
            self.items
                .iter()
                .filter(|i| i.label.to_lowercase().contains(&query))
                .map(|i| i.id)
                .collect()
        };
        // Reset highlight to first enabled
        self.highlighted_index = None;
        for (i, &id) in self.filtered_ids.iter().enumerate() {
            if let Some(item) = self.items.iter().find(|it| it.id == id) {
                if item.enabled {
                    self.highlighted_index = Some(i);
                    break;
                }
            }
        }
        // Clamp scroll
        let max_scroll = self.max_scroll_row();
        if self.popup_scroll_row > max_scroll {
            self.popup_scroll_row = max_scroll;
        }
    }

    fn toggle_item(&mut self, id: u64) {
        let entry = TagEntry::Item(id);
        if self.working_set.contains(&entry) {
            self.working_set.remove(&entry);
            self.working_order.retain(|x| *x != entry);
        } else {
            if let Some(max) = self.max_selections {
                if self.working_set.len() >= max {
                    return;
                }
            }
            if let Some(item) = self.items.iter().find(|it| it.id == id) {
                if !item.enabled {
                    return;
                }
            }
            self.working_set.insert(entry.clone());
            self.working_order.push(entry);
        }
    }

    fn commit(&mut self) {
        if self.working_set != self.committed_set {
            self.committed_set = self.working_set.clone();
            self.committed_order = self.working_order.clone();
            self.fire_on_change();
        }
    }

    fn revert(&mut self) {
        self.working_set = self.committed_set.clone();
        self.working_order = self.committed_order.clone();
        self.filter_field = Self::make_filter_field();
        self.refilter();
    }

    fn remove_chip(&mut self, entry: &TagEntry) {
        self.committed_set.remove(entry);
        self.committed_order.retain(|x| x != entry);
        self.working_set = self.committed_set.clone();
        self.working_order = self.committed_order.clone();
        self.fire_on_change();
    }

    fn fire_on_change(&mut self) {
        if let Some(ref mut cb) = self.on_change {
            cb(&self.committed_order);
        }
    }

    fn open_popup(&mut self) {
        if self.tag_creation_mode == TagCreationMode::FreeFormOnly {
            return;
        }
        if matches!(
            self.policy,
            TagInputPolicy::Locked | TagInputPolicy::ReadOnly
        ) {
            return;
        }
        self.working_set = self.committed_set.clone();
        self.working_order = self.committed_order.clone();
        self.filter_field = Self::make_filter_field();
        self.refilter();
        self.popup_open = true;
        self.popup_scroll_row = 0;
        self.highlighted_index = None;
        // Pre-highlight first enabled item
        for (i, &id) in self.filtered_ids.iter().enumerate() {
            if let Some(item) = self.items.iter().find(|it| it.id == id) {
                if item.enabled {
                    self.highlighted_index = Some(i);
                    break;
                }
            }
        }
    }

    fn close_popup_commit(&mut self) {
        self.commit();
        self.popup_open = false;
        self.filter_field = Self::make_filter_field();
        self.refilter();
        if self.tag_creation_mode == TagCreationMode::Hybrid {
            self.active_zone = InternalZone::Inline;
        } else {
            self.active_zone = InternalZone::List;
            self.in_capture = false;
        }
    }

    fn close_popup_revert(&mut self) {
        self.revert();
        self.popup_open = false;
        if self.tag_creation_mode == TagCreationMode::Hybrid {
            self.active_zone = InternalZone::Inline;
        } else {
            self.active_zone = InternalZone::List;
            self.in_capture = false;
        }
    }

    fn visible_rows(&self) -> usize {
        let max_rows = 8; // will be read from theme in layout
        self.filtered_ids.len().min(max_rows)
    }

    fn max_scroll_row(&self) -> usize {
        self.filtered_ids.len().saturating_sub(self.visible_rows())
    }

    fn ensure_highlight_visible(&mut self) {
        let Some(idx) = self.highlighted_index else {
            return;
        };
        let visible = self.visible_rows();
        if idx < self.popup_scroll_row {
            self.popup_scroll_row = idx;
        } else if idx >= self.popup_scroll_row + visible {
            self.popup_scroll_row = idx + 1 - visible;
        }
    }

    fn highlight_next_enabled(&mut self) {
        if self.filtered_ids.is_empty() {
            return;
        }
        let start = self.highlighted_index.map(|i| i + 1).unwrap_or(0);
        for i in start..self.filtered_ids.len() {
            let id = self.filtered_ids[i];
            if let Some(item) = self.items.iter().find(|it| it.id == id) {
                if item.enabled {
                    self.highlighted_index = Some(i);
                    return;
                }
            }
        }
        // Wrap: if nothing found after start, stay
    }

    fn highlight_prev_enabled(&mut self) {
        if self.filtered_ids.is_empty() {
            return;
        }
        let start = match self.highlighted_index {
            Some(0) | None => return,
            Some(i) => i - 1,
        };
        for i in (0..=start).rev() {
            let id = self.filtered_ids[i];
            if let Some(item) = self.items.iter().find(|it| it.id == id) {
                if item.enabled {
                    self.highlighted_index = Some(i);
                    return;
                }
            }
        }
    }

    fn popup_row_hit(&self, local_y: f32) -> Option<usize> {
        let filter_offset = if matches!(self.policy, TagInputPolicy::Full) {
            FILTER_ROW_HEIGHT
        } else {
            0.0
        };
        let popup_top = self.control_height + filter_offset;
        if local_y < popup_top {
            return None;
        }
        let local_row = ((local_y - popup_top) / ROW_HEIGHT) as usize;
        if local_row >= self.visible_rows() {
            return None;
        }
        let item_index = self.popup_scroll_row + local_row;
        if item_index < self.filtered_ids.len() {
            Some(item_index)
        } else {
            None
        }
    }

    fn needs_scrollbar(&self) -> bool {
        self.filtered_ids.len() > self.visible_rows()
    }

    fn label_for_id(&self, id: u64) -> &str {
        self.items
            .iter()
            .find(|it| it.id == id)
            .map(|it| it.label.as_str())
            .unwrap_or("?")
    }

    fn label_for_entry(&self, entry: &TagEntry) -> String {
        match entry {
            TagEntry::Item(id) => self
                .items
                .iter()
                .find(|it| it.id == *id)
                .map(|it| it.label.clone())
                .unwrap_or_else(|| "?".to_string()),
            TagEntry::Custom(s) => s.clone(),
        }
    }

    /// Attempt to create a Custom tag from the inline input text.
    fn try_create_tag(&mut self) -> bool {
        let text = self.inline_input.text().trim().to_string();
        if text.is_empty() {
            return false;
        }
        if let Some(validator) = self.tag_validator {
            if !validator(&text) {
                return false;
            }
        }
        let entry = TagEntry::Custom(text);
        if !self.allow_duplicate_tags && self.committed_set.contains(&entry) {
            return false;
        }
        if let Some(max) = self.max_selections {
            if self.committed_set.len() >= max {
                return false;
            }
        }
        self.committed_set.insert(entry.clone());
        self.committed_order.push(entry);
        self.fire_on_change();
        // Clear text without replacing the TextField (preserves in_capture state)
        self.inline_input.clear_document();
        true
    }

    /// Remove the last tag (for Backspace-on-empty behavior).
    fn remove_last_tag(&mut self) {
        if let Some(entry) = self.committed_order.pop() {
            self.committed_set.remove(&entry);
            self.fire_on_change();
        }
    }

    fn can_interact(&self) -> bool {
        matches!(
            self.policy,
            TagInputPolicy::Full | TagInputPolicy::ToggleOnly
        )
    }
}

impl WidgetDowncast for TagInput {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TagInput {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let tf = &cx.theme.geometry.text_field;
        self.control_height = tf.height;
        self.last_layout_width = constraints.max_width;
        if self.tag_creation_mode == TagCreationMode::FreeFormOnly {
            self.affordance_width = 0.0;
        } else {
            self.affordance_width = cx.theme.geometry.combo_box.affordance_width;
        }
        // Layout inline input for modes that use it
        if matches!(
            self.tag_creation_mode,
            TagCreationMode::FreeFormOnly | TagCreationMode::Hybrid
        ) {
            let inline_constraints = Constraints {
                min_width: 0.0,
                max_width: constraints.max_width,
                min_height: 0.0,
                max_height: self.control_height,
            };
            self.inline_input.layout(cx, inline_constraints, &[]);
        }
        // Sync scrollbar config from theme
        self.scrollbar_v.config.thickness = cx.theme.scrollbar_geom.thickness;
        self.scrollbar_v.config.min_thumb_size = cx.theme.scrollbar_geom.min_thumb_size;
        self.scrollbar_v.config.corner_radius = cx.theme.scrollbar_geom.corner_radius;
        self.scrollbar_v.config.hit_expansion = cx.theme.scrollbar_geom.hit_expansion;
        // Sync filter field layout metrics
        let filter_constraints = Constraints {
            min_width: 0.0,
            max_width: constraints.max_width,
            min_height: 0.0,
            max_height: FILTER_ROW_HEIGHT,
        };
        self.filter_field.layout(cx, filter_constraints, &[]);
        LayoutResult::fit(Size::new(constraints.max_width, self.control_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let t = cx.theme;
        let ms = &t.geometry.tag_input;
        let aw = self.affordance_width;
        let font_size = t.typography.font_size;
        let text_padding = t.geometry.text_field.padding_x;

        // ── Control background + border ──
        let (border_color, border_width) = t.control_border(self.focused, self.in_capture);
        let bg_color = t.colors.surfaces.content;
        let radius = ms.radius;

        // Background fill only (no border in DecorationStack)
        cx.scene.push_rounded_rect(
            rect,
            bg_color,
            RoundedCorners::uniform(radius),
            LAYER_CONTENT,
            None,
        );

        // Three-state border stroke (thin outline, NOT a fill)
        cx.scene.push_border_rounded_rect(
            rect,
            border_color,
            border_width,
            RoundedCorners::uniform(radius),
            LAYER_CONTENT + 1,
            None,
        );

        // ── Content area (left of affordance) ──
        let content_width = (rect.width - aw).max(0.0);
        let mut chip_rects_out: Vec<ChipRect> = Vec::new();

        let selection_ref = if self.popup_open {
            &self.working_order
        } else {
            &self.committed_order
        };

        let show_placeholder = selection_ref.is_empty()
            && !matches!(
                self.tag_creation_mode,
                TagCreationMode::FreeFormOnly | TagCreationMode::Hybrid
            );

        if show_placeholder {
            // ── Placeholder ──
            if !self.placeholder.is_empty() {
                let run = cx.text_engine.shape(&self.placeholder, font_size);
                let baseline_y = rect.y
                    + crate::core::text_engine::compute_control_text_baseline_y(
                        rect.height,
                        run.ascent,
                        run.descent,
                        t.typography.baseline_offset,
                    );
                let text_y = baseline_y - run.ascent;
                cx.scene.push_text_with_backgrounds(
                    &run,
                    rect.x + text_padding,
                    text_y,
                    t.colors.typography.muted,
                    vec![],
                    LAYER_CONTENT,
                    None,
                );
            }
        } else {
            match self.display_mode {
                TagDisplayMode::Chips => {
                    let chip_h = ms.chip_height;
                    let chip_y = rect.y + (rect.height - chip_h) / 2.0;
                    let mut chip_x = rect.x + text_padding;
                    let max_x = rect.x + content_width - text_padding;
                    let mut overflow_count = 0usize;

                    for entry in selection_ref.iter() {
                        let label = self.label_for_entry(entry);
                        let label_run = cx.text_engine.shape(&label, font_size);
                        let close_w = ms.chip_close_size;
                        let chip_w =
                            ms.chip_padding_x + label_run.width + ms.chip_padding_x + close_w;

                        if chip_x + chip_w > max_x && !chip_rects_out.is_empty() {
                            // Count remaining as overflow
                            overflow_count = selection_ref.len() - chip_rects_out.len();
                            break;
                        }

                        let chip_rect = RectF::new(chip_x, chip_y, chip_w, chip_h);
                        // Chip background
                        cx.scene.push_rounded_rect(
                            chip_rect,
                            t.colors.controls.background,
                            RoundedCorners::uniform(ms.chip_radius),
                            LAYER_CONTENT,
                            None,
                        );
                        // Chip border
                        cx.scene.push_border_rounded_rect(
                            chip_rect,
                            t.colors.borders.subtle,
                            0.5,
                            RoundedCorners::uniform(ms.chip_radius),
                            LAYER_CONTENT + 1,
                            None,
                        );

                        // Chip label
                        let baseline_y = chip_y
                            + crate::core::text_engine::compute_control_text_baseline_y(
                                chip_h,
                                label_run.ascent,
                                label_run.descent,
                                t.typography.baseline_offset,
                            );
                        let label_y = baseline_y - label_run.ascent;
                        cx.scene.push_text_with_backgrounds(
                            &label_run,
                            chip_x + ms.chip_padding_x,
                            label_y,
                            t.colors.typography.primary,
                            vec![],
                            LAYER_CONTENT,
                            None,
                        );

                        // × close button
                        let close_x = chip_x + chip_w - close_w;
                        let close_rect = RectF::new(close_x, chip_y, close_w, chip_h);
                        let x_run = cx.text_engine.shape("\u{00D7}", font_size); // ×
                        let baseline_y = chip_y
                            + crate::core::text_engine::compute_control_text_baseline_y(
                                chip_h,
                                x_run.ascent,
                                x_run.descent,
                                t.typography.baseline_offset,
                            );
                        let x_text_y = baseline_y - x_run.ascent;
                        let x_text_x = close_x + (close_w - x_run.width) / 2.0;
                        cx.scene.push_text_with_backgrounds(
                            &x_run,
                            x_text_x,
                            x_text_y,
                            t.colors.typography.muted,
                            vec![],
                            LAYER_CONTENT,
                            None,
                        );

                        let local_close_rect = RectF::new(
                            close_rect.x - rect.x,
                            close_rect.y - rect.y,
                            close_rect.width,
                            close_rect.height,
                        );
                        chip_rects_out.push(ChipRect {
                            entry: entry.clone(),
                            close_rect: local_close_rect,
                        });
                        chip_x += chip_w + ms.chip_gap;
                    }

                    // Overflow badge
                    if overflow_count > 0 {
                        let badge_text = format!("+{}", overflow_count);
                        let badge_run = cx.text_engine.shape(&badge_text, font_size);
                        let baseline_y = chip_y
                            + crate::core::text_engine::compute_control_text_baseline_y(
                                chip_h,
                                badge_run.ascent,
                                badge_run.descent,
                                t.typography.baseline_offset,
                            );
                        let badge_y = baseline_y - badge_run.ascent;
                        cx.scene.push_text_with_backgrounds(
                            &badge_run,
                            chip_x,
                            badge_y,
                            t.colors.typography.muted,
                            vec![],
                            LAYER_CONTENT,
                            None,
                        );
                    }

                    // FreeFormOnly/Hybrid: render inline input after last chip
                    if matches!(
                        self.tag_creation_mode,
                        TagCreationMode::FreeFormOnly | TagCreationMode::Hybrid
                    ) {
                        let remaining_w = (max_x - chip_x).max(60.0);
                        let input_text = self.inline_input.text();
                        let display_text = if input_text.is_empty() && !self.in_capture {
                            "Add tag..."
                        } else {
                            input_text
                        };
                        let text_color = if input_text.is_empty() && !self.in_capture {
                            t.colors.typography.muted
                        } else {
                            t.colors.typography.primary
                        };

                        if !display_text.is_empty() {
                            let run = cx.text_engine.shape(display_text, font_size);
                            let baseline_y = rect.y
                                + crate::core::text_engine::compute_control_text_baseline_y(
                                    rect.height,
                                    run.ascent,
                                    run.descent,
                                    t.typography.baseline_offset,
                                );
                            let text_y = baseline_y - run.ascent;
                            cx.scene.push_text_with_backgrounds(
                                &run,
                                chip_x,
                                text_y,
                                text_color,
                                vec![],
                                LAYER_CONTENT,
                                None,
                            );
                        }

                        // Caret
                        if self.in_capture {
                            let blink = (cx.frame_time_ms() / 500) % 2 == 0;
                            if blink {
                                let cursor_pos =
                                    self.inline_input.cursor_pos().min(input_text.len());
                                let caret_x = if cursor_pos > 0 && !input_text.is_empty() {
                                    cx.text_engine
                                        .shape(&input_text[..cursor_pos], font_size)
                                        .width
                                } else {
                                    0.0
                                };
                                let measure_text = if input_text.is_empty() {
                                    "I"
                                } else {
                                    input_text
                                };
                                let run = cx.text_engine.shape(measure_text, font_size);
                                let baseline_y = rect.y
                                    + crate::core::text_engine::compute_control_text_baseline_y(
                                        rect.height,
                                        run.ascent,
                                        run.descent,
                                        t.typography.baseline_offset,
                                    );
                                let text_y = baseline_y - run.ascent;
                                cx.scene.push_rect(
                                    RectF::new(
                                        chip_x + caret_x,
                                        text_y,
                                        t.typography.caret_thickness,
                                        run.ascent + run.descent,
                                    ),
                                    t.colors.accents.primary,
                                    LAYER_CONTENT + 1,
                                    None,
                                );
                            }
                        }
                    }
                }
                TagDisplayMode::CountBadge => {
                    let text = format!("{} selected", selection_ref.len());
                    let run = cx.text_engine.shape(&text, font_size);
                    let baseline_y = rect.y
                        + crate::core::text_engine::compute_control_text_baseline_y(
                            rect.height,
                            run.ascent,
                            run.descent,
                            t.typography.baseline_offset,
                        );
                    let text_y = baseline_y - run.ascent;
                    cx.scene.push_text_with_backgrounds(
                        &run,
                        rect.x + text_padding,
                        text_y,
                        t.colors.typography.primary,
                        vec![],
                        LAYER_CONTENT,
                        None,
                    );
                }
                TagDisplayMode::Summary => {
                    let max_show = 2;
                    let labels: Vec<String> = selection_ref
                        .iter()
                        .take(max_show)
                        .map(|entry| self.label_for_entry(entry))
                        .collect();
                    let remaining = selection_ref.len().saturating_sub(max_show);
                    let text = if remaining > 0 {
                        format!("{} + {} more", labels.join(", "), remaining)
                    } else {
                        labels.join(", ")
                    };
                    let run = cx.text_engine.shape(&text, font_size);
                    let baseline_y = rect.y
                        + crate::core::text_engine::compute_control_text_baseline_y(
                            rect.height,
                            run.ascent,
                            run.descent,
                            t.typography.baseline_offset,
                        );
                    let text_y = baseline_y - run.ascent;
                    cx.scene.push_text_with_backgrounds(
                        &run,
                        rect.x + text_padding,
                        text_y,
                        t.colors.typography.primary,
                        vec![],
                        LAYER_CONTENT,
                        None,
                    );
                }
            }
        }

        self.chip_rects.set(chip_rects_out);

        // ── Affordance (▼) ── (hidden in FreeFormOnly, shown in Hybrid)
        if self.tag_creation_mode == TagCreationMode::FreeFormOnly {
            return;
        }
        let aff_rect = RectF {
            x: rect.x + rect.width - aw,
            y: rect.y,
            width: aw,
            height: rect.height,
        };
        let indicator_color = if matches!(
            self.policy,
            TagInputPolicy::Locked | TagInputPolicy::ReadOnly
        ) {
            t.colors.typography.muted
        } else {
            t.colors.typography.primary
        };
        let bar_width = (aw * 0.45).round();
        let bar_height = 1.5;
        let bar_x = aff_rect.x + (aff_rect.width - bar_width) / 2.0;
        let bar_radius = RoundedCorners::uniform(0.5);
        if self.popup_open {
            let bar_y = aff_rect.y + (aff_rect.height - bar_height) / 2.0;
            cx.scene.push_rounded_rect(
                RectF::new(bar_x, bar_y, bar_width, bar_height),
                indicator_color,
                bar_radius,
                LAYER_CONTENT,
                None,
            );
        } else {
            let gap = 3.0;
            let total_h = bar_height * 2.0 + gap;
            let top_y = aff_rect.y + (aff_rect.height - total_h) / 2.0;
            cx.scene.push_rounded_rect(
                RectF::new(bar_x, top_y, bar_width, bar_height),
                indicator_color,
                bar_radius,
                LAYER_CONTENT,
                None,
            );
            cx.scene.push_rounded_rect(
                RectF::new(bar_x, top_y + bar_height + gap, bar_width, bar_height),
                indicator_color,
                bar_radius,
                LAYER_CONTENT,
                None,
            );
        }
    }

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        if !self.popup_open {
            return;
        }
        let visible_rows = self.visible_rows();
        if visible_rows == 0 && self.filter_field.text().is_empty() {
            return;
        }
        let visible_rows = visible_rows.max(1); // at least 1 row for "no matches"

        let t = cx.theme;
        let font_size = t.typography.font_size;
        let text_padding = t.geometry.text_field.padding_x;
        let list_colors = &t.colors.list;

        let has_filter = matches!(self.policy, TagInputPolicy::Full);
        let filter_height = if has_filter { FILTER_ROW_HEIGHT } else { 0.0 };
        let popup_body_height = visible_rows as f32 * ROW_HEIGHT;
        let popup_height = filter_height + popup_body_height;

        let popup_rect = RectF {
            x: rect.x,
            y: rect.y + rect.height,
            width: rect.width,
            height: popup_height,
        };

        // Backdrop
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect: RectF::new(0.0, 0.0, 100_000.0, 100_000.0),
            owner_abs_rect: rect,
            widget_id: tree_widget_id,
        });

        // Popup region
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect: popup_rect,
            owner_abs_rect: rect,
            widget_id: tree_widget_id,
        });

        // Popup border
        cx.scene.push_border_rect(
            popup_rect,
            t.colors.borders.default,
            1.0,
            LAYER_OVERLAY,
            None,
        );

        // Popup background
        let bg_run = cx.text_engine.shape(" ", font_size);
        cx.scene.push_text_with_backgrounds(
            &bg_run,
            popup_rect.x,
            popup_rect.y,
            list_colors.row_background,
            vec![TextBackgroundSpan {
                x_offset: 0.0,
                y_offset: 0.0,
                width: popup_rect.width,
                height: popup_height,
                color: list_colors.row_background,
            }],
            POPUP_TEXT_LAYER - 1,
            None,
        );

        // Filter field — manual rendering at popup z-layer
        // (TextField.paint() uses z=0, buried under popup background)
        if has_filter {
            let filter_y = popup_rect.y;
            let filter_text = self.filter_field.text();
            let display_text = if filter_text.is_empty() {
                "Type to filter..."
            } else {
                filter_text
            };
            let text_color = if filter_text.is_empty() {
                t.colors.typography.muted
            } else {
                t.colors.typography.primary
            };
            let run = cx.text_engine.shape(display_text, font_size);
            let baseline_y = filter_y
                + crate::core::text_engine::compute_control_text_baseline_y(
                    FILTER_ROW_HEIGHT,
                    run.ascent,
                    run.descent,
                    t.typography.baseline_offset,
                );
            let text_y = baseline_y - run.ascent;

            // Filter row background
            let mut bgs = vec![TextBackgroundSpan {
                x_offset: -text_padding,
                y_offset: -(text_y - filter_y),
                width: popup_rect.width,
                height: FILTER_ROW_HEIGHT,
                color: t.colors.surfaces.level1,
            }];

            // Selection highlight
            let sel = self.filter_field.selection();
            let filter_text = self.filter_field.text();
            if sel.anchor != sel.head && !filter_text.is_empty() {
                let sel_start = sel.anchor.min(sel.head);
                let sel_end = sel.anchor.max(sel.head);
                // Clamp to text length
                let sel_start = sel_start.min(filter_text.len());
                let sel_end = sel_end.min(filter_text.len());

                if sel_start < sel_end
                    && filter_text.is_char_boundary(sel_start)
                    && filter_text.is_char_boundary(sel_end)
                {
                    let prefix_width = if sel_start > 0 {
                        cx.text_engine
                            .shape(&filter_text[..sel_start], font_size)
                            .width
                    } else {
                        0.0
                    };
                    let sel_width = cx
                        .text_engine
                        .shape(&filter_text[sel_start..sel_end], font_size)
                        .width;

                    let mut sel_color = t.colors.accents.muted;
                    sel_color.a = t.typography.selection_alpha;

                    bgs.push(TextBackgroundSpan {
                        x_offset: prefix_width,
                        y_offset: 0.0,
                        width: sel_width,
                        height: run.ascent + run.descent,
                        color: sel_color,
                    });
                }
            }

            // Caret — only in Filter zone
            if self.active_zone == InternalZone::Filter {
                let blink = (cx.frame_time_ms() / 500) % 2 == 0;
                if blink {
                    let cursor_pos = self.filter_field.cursor_pos().min(filter_text.len());
                    let caret_x = if cursor_pos > 0
                        && !filter_text.is_empty()
                        && filter_text.is_char_boundary(cursor_pos)
                    {
                        cx.text_engine
                            .shape(&filter_text[..cursor_pos], font_size)
                            .width
                    } else {
                        0.0
                    };
                    bgs.push(TextBackgroundSpan {
                        x_offset: caret_x,
                        y_offset: 0.0,
                        width: t.typography.caret_thickness,
                        height: run.ascent + run.descent,
                        color: t.colors.accents.primary,
                    });
                }
            }

            // Separator line below filter
            bgs.push(TextBackgroundSpan {
                x_offset: -text_padding,
                y_offset: -(text_y - filter_y) + FILTER_ROW_HEIGHT - 1.0,
                width: popup_rect.width,
                height: 1.0,
                color: t.colors.borders.subtle,
            });

            cx.scene.push_text_with_backgrounds(
                &run,
                popup_rect.x + text_padding,
                text_y,
                text_color,
                bgs,
                POPUP_TEXT_LAYER,
                None,
            );
        }

        // Item rows
        let row_base_y = popup_rect.y + filter_height;
        if self.filtered_ids.is_empty() {
            // "No matches" row
            let label = "No matches";
            let run = cx.text_engine.shape(label, font_size);
            let text_x = popup_rect.x + text_padding;
            let text_y = row_base_y + (ROW_HEIGHT - run.height) / 2.0;
            let bgs = vec![TextBackgroundSpan {
                x_offset: -text_padding,
                y_offset: -(text_y - row_base_y),
                width: popup_rect.width,
                height: ROW_HEIGHT,
                color: list_colors.row_background,
            }];
            cx.scene.push_text_with_backgrounds(
                &run,
                text_x,
                text_y,
                t.colors.typography.muted,
                bgs,
                POPUP_TEXT_LAYER,
                None,
            );
        } else {
            for i in 0..visible_rows {
                let item_index = self.popup_scroll_row + i;
                if item_index >= self.filtered_ids.len() {
                    break;
                }
                let id = self.filtered_ids[item_index];
                let item = self.items.iter().find(|it| it.id == id);
                let label = item.map(|it| it.label.as_str()).unwrap_or("?");
                let enabled = item.map(|it| it.enabled).unwrap_or(false);
                let checked = self.working_set.contains(&TagEntry::Item(id));
                let highlighted = self.highlighted_index == Some(item_index);

                let row_y = row_base_y + i as f32 * ROW_HEIGHT;

                let bg_color = if highlighted && enabled {
                    t.colors.accents.background
                } else {
                    list_colors.row_background
                };

                // At max_selections and not checked → muted
                let at_limit = self
                    .max_selections
                    .map(|m| self.working_set.len() >= m)
                    .unwrap_or(false);

                // Checkbox indicator (separate run for distinct color)
                let check_char = if checked { "\u{2611} " } else { "\u{2610} " }; // ☑ / ☐
                let check_run = cx.text_engine.shape(check_char, font_size);
                let text_x = popup_rect.x + text_padding;
                let text_y = row_y + (ROW_HEIGHT - check_run.height) / 2.0;

                let check_color = if !enabled {
                    t.colors.typography.muted
                } else if checked {
                    t.colors.accents.primary
                } else {
                    t.colors.borders.default
                };

                // Row background via the checkbox run's background span
                let bgs = vec![TextBackgroundSpan {
                    x_offset: -text_padding,
                    y_offset: -(text_y - row_y),
                    width: popup_rect.width,
                    height: ROW_HEIGHT,
                    color: bg_color,
                }];

                cx.scene.push_text_with_backgrounds(
                    &check_run,
                    text_x,
                    text_y,
                    check_color,
                    bgs,
                    POPUP_TEXT_LAYER,
                    None,
                );

                // Label (separate run)
                let label_run = cx.text_engine.shape(label, font_size);
                let label_x = text_x + check_run.width;
                let label_color = if !enabled || (at_limit && !checked) {
                    t.colors.typography.muted
                } else {
                    t.colors.typography.primary
                };

                cx.scene.push_text_with_backgrounds(
                    &label_run,
                    label_x,
                    text_y,
                    label_color,
                    vec![],
                    POPUP_TEXT_LAYER,
                    None,
                );
            }
        }

        // Scrollbar
        if self.needs_scrollbar() {
            let content = self.filtered_ids.len() as f32 * ROW_HEIGHT;
            let viewport = visible_rows as f32 * ROW_HEIGHT;
            let scroll_px = self.popup_scroll_row as f32 * ROW_HEIGHT;
            let border = 1.0;
            let inset_w = popup_rect.width - border;
            let inset_h = popup_body_height - 2.0 * border;
            let local_rect = RectF::new(0.0, 0.0, inset_w, inset_h);
            let sb_layout = self
                .scrollbar_v
                .layout(local_rect, inset_h, content, viewport, scroll_px);

            let sb_offset_y = popup_rect.y + filter_height + border;
            cx.scene.push_rect(
                RectF::new(
                    popup_rect.x + sb_layout.track.x,
                    sb_offset_y + sb_layout.track.y,
                    sb_layout.track.width,
                    sb_layout.track.height,
                ),
                t.colors.scrollbars.track,
                LAYER_OVERLAY + 1,
                None,
            );
            cx.scene.push_rect(
                RectF::new(
                    popup_rect.x + sb_layout.thumb.x,
                    sb_offset_y + sb_layout.thumb.y,
                    sb_layout.thumb.width,
                    sb_layout.thumb.height,
                ),
                self.scrollbar_v.thumb_color(&t.colors),
                LAYER_OVERLAY + 1,
                None,
            );
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Scrollbar drag continuation
        if self.scrollbar_v.dragging {
            if let Event::Pointer(pe) = event {
                match pe.kind {
                    PointerEventKind::Move => {
                        let (_, global_y) = pe.global_pos;
                        let scroll_px = self.scrollbar_v.update_drag(global_y);
                        let max_scroll_rows =
                            self.filtered_ids.len().saturating_sub(self.visible_rows());
                        self.popup_scroll_row = (scroll_px / ROW_HEIGHT)
                            .round()
                            .max(0.0)
                            .min(max_scroll_rows as f32)
                            as usize;
                        return true;
                    }
                    PointerEventKind::Up => {
                        self.scrollbar_v.end_drag();
                        return true;
                    }
                    _ => {}
                }
            }
        }

        if phase != EventPhase::Target {
            return false;
        }

        // ── Inline zone: inline input routing (FreeFormOnly + Hybrid) ──
        if self.active_zone == InternalZone::Inline && self.in_capture {
            match event {
                Event::Key(ke) if ke.is_down => match ke.key_code {
                    KeyCode::Enter if self.trigger_keys.enter => {
                        self.try_create_tag();
                        return true;
                    }
                    KeyCode::Tab if self.trigger_keys.tab => {
                        self.try_create_tag();
                        return true;
                    }
                    KeyCode::Tab => {
                        return false;
                    }
                    KeyCode::Down if self.tag_creation_mode == TagCreationMode::Hybrid => {
                        self.inline_input.on_capture_leave(cx);
                        self.open_popup();
                        self.active_zone = InternalZone::List;
                        return true;
                    }
                    KeyCode::Up if self.tag_creation_mode == TagCreationMode::Hybrid => {
                        self.inline_input.on_capture_leave(cx);
                        self.open_popup();
                        self.active_zone = InternalZone::List;
                        if !self.filtered_ids.is_empty() {
                            for (i, &id) in self.filtered_ids.iter().enumerate().rev() {
                                if let Some(item) = self.items.iter().find(|it| it.id == id) {
                                    if item.enabled {
                                        self.highlighted_index = Some(i);
                                        break;
                                    }
                                }
                            }
                            self.ensure_highlight_visible();
                        }
                        return true;
                    }
                    KeyCode::Backspace => {
                        if self.inline_input.text().is_empty() {
                            self.remove_last_tag();
                            return true;
                        }
                        self.inline_input.handle_event(cx, event, phase);
                        return true;
                    }
                    _ => {
                        self.inline_input.handle_event(cx, event, phase);
                        return true;
                    }
                },
                Event::Text(te) => {
                    if self.trigger_keys.comma && te.text == "," {
                        self.try_create_tag();
                        return true;
                    }
                    self.inline_input.handle_event(cx, event, phase);
                    return true;
                }
                Event::Pointer(pe) => match pe.kind {
                    PointerEventKind::Down => {
                        cx.request_keyboard_capture();
                        cx.request_focus();
                        return true;
                    }
                    _ => return false,
                },
                _ => return false,
            }
        }

        match event {
            Event::Key(ke) if ke.is_down => match ke.key_code {
                // ── Popup Closed ──
                KeyCode::Enter | KeyCode::Space if !self.popup_open => {
                    if self.can_interact() {
                        self.open_popup();
                        cx.request_focus();
                    }
                    true
                }
                // ── Popup Open — shared across zones ──
                // INV-276B-NO-CREATE-IN-POPUP: Enter in popup toggles item, never creates tag.
                KeyCode::Enter if self.popup_open => {
                    if self.active_zone == InternalZone::List {
                        if let Some(idx) = self.highlighted_index {
                            if idx < self.filtered_ids.len() {
                                let id = self.filtered_ids[idx];
                                self.toggle_item(id);
                            }
                        }
                        if self.highlighted_index.is_none() {
                            self.close_popup_commit();
                            if self.tag_creation_mode != TagCreationMode::Hybrid {
                                cx.release_keyboard_capture();
                            }
                        }
                    } else {
                        // Filter zone: close and commit
                        self.filter_field.on_capture_leave(cx);
                        self.close_popup_commit();
                        if self.tag_creation_mode != TagCreationMode::Hybrid {
                            cx.release_keyboard_capture();
                        }
                    }
                    true
                }
                KeyCode::Tab => {
                    if self.popup_open {
                        self.close_popup_commit();
                        cx.release_keyboard_capture();
                    }
                    false // propagate Tab
                }
                // ── Popup Open — List Zone ──
                KeyCode::Space if self.popup_open && self.active_zone == InternalZone::List => {
                    if let Some(idx) = self.highlighted_index {
                        if idx < self.filtered_ids.len() {
                            let id = self.filtered_ids[idx];
                            self.toggle_item(id);
                        }
                    }
                    true
                }
                KeyCode::Down if self.popup_open && self.active_zone == InternalZone::List => {
                    self.highlight_next_enabled();
                    self.ensure_highlight_visible();
                    true
                }
                KeyCode::Up if self.popup_open && self.active_zone == InternalZone::List => {
                    self.highlight_prev_enabled();
                    self.ensure_highlight_visible();
                    true
                }
                KeyCode::Home if self.popup_open && self.active_zone == InternalZone::List => {
                    if !self.filtered_ids.is_empty() {
                        for (i, &id) in self.filtered_ids.iter().enumerate() {
                            if let Some(item) = self.items.iter().find(|it| it.id == id) {
                                if item.enabled {
                                    self.highlighted_index = Some(i);
                                    break;
                                }
                            }
                        }
                        self.ensure_highlight_visible();
                    }
                    true
                }
                KeyCode::End if self.popup_open && self.active_zone == InternalZone::List => {
                    if !self.filtered_ids.is_empty() {
                        for (i, &id) in self.filtered_ids.iter().enumerate().rev() {
                            if let Some(item) = self.items.iter().find(|it| it.id == id) {
                                if item.enabled {
                                    self.highlighted_index = Some(i);
                                    break;
                                }
                            }
                        }
                        self.ensure_highlight_visible();
                    }
                    true
                }
                KeyCode::PageDown if self.popup_open && self.active_zone == InternalZone::List => {
                    if !self.filtered_ids.is_empty() {
                        let visible = self.visible_rows();
                        let last = self.filtered_ids.len() - 1;
                        let idx = self.highlighted_index.unwrap_or(0);
                        self.highlighted_index = Some((idx + visible).min(last));
                        self.ensure_highlight_visible();
                    }
                    true
                }
                KeyCode::PageUp if self.popup_open && self.active_zone == InternalZone::List => {
                    if !self.filtered_ids.is_empty() {
                        let visible = self.visible_rows();
                        let idx = self.highlighted_index.unwrap_or(0);
                        self.highlighted_index = Some(idx.saturating_sub(visible));
                        self.ensure_highlight_visible();
                    }
                    true
                }
                // ── Popup Open — Filter Zone ──
                KeyCode::Space if self.popup_open && self.active_zone == InternalZone::Filter => {
                    if !self.filter_field.text().is_empty() {
                        // Insert space character into filter
                        let handled = self.filter_field.handle_event(cx, event, phase);
                        if handled {
                            self.refilter_from_field();
                        }
                        handled
                    } else {
                        // Filter empty → toggle highlighted item (same as List zone)
                        if let Some(idx) = self.highlighted_index {
                            if idx < self.filtered_ids.len() {
                                let id = self.filtered_ids[idx];
                                self.toggle_item(id);
                            }
                        }
                        true
                    }
                }
                KeyCode::Down if self.popup_open && self.active_zone == InternalZone::Filter => {
                    // Implicit zone switch to List + navigate
                    self.filter_field.on_capture_leave(cx);
                    self.active_zone = InternalZone::List;
                    self.highlight_next_enabled();
                    self.ensure_highlight_visible();
                    true
                }
                KeyCode::Up if self.popup_open && self.active_zone == InternalZone::Filter => {
                    // Implicit zone switch to List + navigate
                    self.filter_field.on_capture_leave(cx);
                    self.active_zone = InternalZone::List;
                    self.highlight_prev_enabled();
                    self.ensure_highlight_visible();
                    true
                }
                KeyCode::Backspace
                    if self.popup_open && self.active_zone == InternalZone::Filter =>
                {
                    if self.filter_field.text().is_empty()
                        && self.tag_creation_mode == TagCreationMode::Hybrid
                    {
                        // Remove last tag from working set
                        if let Some(entry) = self.working_order.pop() {
                            self.working_set.remove(&entry);
                        }
                        true
                    } else {
                        // Non-empty: forward to filter TextField
                        let handled = self.filter_field.handle_event(cx, event, phase);
                        if handled {
                            self.refilter_from_field();
                        }
                        true
                    }
                }
                _ if self.popup_open && self.active_zone == InternalZone::Filter => {
                    // All other keys in Filter zone: forward to TextField
                    let handled = self.filter_field.handle_event(cx, event, phase);
                    if handled {
                        self.refilter_from_field();
                    }
                    true // Filter zone owns all keyboard input
                }
                // ── Popup Open — List Zone — remaining keys are no-op ──
                _ if self.popup_open && self.active_zone == InternalZone::List => true,
                _ => false,
            },
            // ── Event::Text — zone-aware routing ──
            Event::Text(te) if self.popup_open => {
                if self.active_zone == InternalZone::List {
                    match te.text.as_str() {
                        "j" | "J" => {
                            self.highlight_next_enabled();
                            self.ensure_highlight_visible();
                            true
                        }
                        "k" | "K" => {
                            self.highlight_prev_enabled();
                            self.ensure_highlight_visible();
                            true
                        }
                        "f" | "F" if matches!(self.policy, TagInputPolicy::Full) => {
                            self.active_zone = InternalZone::Filter;
                            self.filter_field.on_capture_enter(cx);
                            self.filter_field.select_all();
                            true
                        }
                        _ => false,
                    }
                } else {
                    // Filter zone: forward to TextField
                    let handled = self.filter_field.handle_event(cx, event, phase);
                    if handled {
                        self.refilter_from_field();
                    }
                    handled
                }
            }
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    let (local_x, local_y) = pe.local_pos;

                    // Dismiss popup on outside click (backdrop hit region)
                    if self.popup_open {
                        let filter_offset = if matches!(self.policy, TagInputPolicy::Full) {
                            FILTER_ROW_HEIGHT
                        } else {
                            0.0
                        };
                        let popup_height =
                            filter_offset + self.visible_rows().max(1) as f32 * ROW_HEIGHT;
                        let in_bounds = local_x >= 0.0
                            && local_x < self.last_layout_width
                            && local_y >= 0.0
                            && local_y < self.control_height + popup_height;
                        if !in_bounds {
                            self.close_popup_commit();
                            if self.tag_creation_mode != TagCreationMode::Hybrid {
                                cx.release_keyboard_capture();
                            }
                            return true;
                        }
                    }

                    if local_y < self.control_height {
                        // Click on control area
                        // Check chip × hit
                        if self.can_interact() && matches!(self.display_mode, TagDisplayMode::Chips)
                        {
                            let rects = self.chip_rects.take();
                            let hit = rects
                                .iter()
                                .find(|cr| cr.close_rect.contains(Point::new(local_x, local_y)))
                                .map(|cr| cr.entry.clone());
                            self.chip_rects.set(rects);
                            if let Some(entry) = hit {
                                self.remove_chip(&entry);
                                return true;
                            }
                        }
                        // Toggle popup / enter capture
                        if self.can_interact() {
                            if matches!(
                                self.tag_creation_mode,
                                TagCreationMode::FreeFormOnly | TagCreationMode::Hybrid
                            ) {
                                cx.request_keyboard_capture();
                            } else if self.popup_open {
                                self.close_popup_commit();
                            } else {
                                self.open_popup();
                            }
                        }
                        cx.request_focus();
                        true
                    } else if self.popup_open {
                        // Click in popup area
                        // Scrollbar hit check
                        if self.needs_scrollbar() {
                            let filter_offset = if matches!(self.policy, TagInputPolicy::Full) {
                                FILTER_ROW_HEIGHT
                            } else {
                                0.0
                            };
                            let visible = self.visible_rows();
                            let content = self.filtered_ids.len() as f32 * ROW_HEIGHT;
                            let viewport = visible as f32 * ROW_HEIGHT;
                            let scroll_px = self.popup_scroll_row as f32 * ROW_HEIGHT;
                            let border = 1.0;
                            let inset_w = self.last_layout_width - border;
                            let inset_h = viewport - 2.0 * border;
                            let local_rect = RectF::new(0.0, 0.0, inset_w, inset_h);
                            let sb_layout = self
                                .scrollbar_v
                                .layout(local_rect, inset_h, content, viewport, scroll_px);
                            let popup_local = Point::new(
                                local_x,
                                local_y - self.control_height - filter_offset - border,
                            );

                            if sb_layout.hit_rect.contains(popup_local) {
                                let max_scroll_rows =
                                    self.filtered_ids.len().saturating_sub(visible);
                                let max_scroll_px = content - viewport;
                                if sb_layout.thumb.contains(popup_local) {
                                    let global_rect = cx
                                        .widget_global_rect()
                                        .unwrap_or(RectF::new(0.0, 0.0, 0.0, 0.0));
                                    let popup_global_y = global_rect.y
                                        + self.control_height
                                        + filter_offset
                                        + border;
                                    let track_top = popup_global_y + sb_layout.track.y;
                                    let track_bottom = track_top + sb_layout.track.height;
                                    let (_, global_y) = pe.global_pos;
                                    self.scrollbar_v.begin_drag(
                                        global_y,
                                        scroll_px,
                                        track_top,
                                        track_bottom,
                                        sb_layout.thumb.height,
                                        max_scroll_px,
                                    );
                                    if let Some(button) = pe.button {
                                        cx.capture_pointer(button);
                                    }
                                } else {
                                    if popup_local.y < sb_layout.thumb.y {
                                        self.popup_scroll_row =
                                            self.popup_scroll_row.saturating_sub(visible);
                                    } else {
                                        self.popup_scroll_row =
                                            (self.popup_scroll_row + visible).min(max_scroll_rows);
                                    }
                                }
                                return true;
                            }
                        }

                        // Row hit — toggle item
                        if let Some(item_index) = self.popup_row_hit(local_y) {
                            let id = self.filtered_ids[item_index];
                            self.highlighted_index = Some(item_index);
                            self.toggle_item(id);
                            true
                        } else {
                            true // absorb click in filter area
                        }
                    } else {
                        false
                    }
                }
                PointerEventKind::Move => {
                    if !self.popup_open {
                        return false;
                    }
                    let (_, local_y) = pe.local_pos;
                    if let Some(item_index) = self.popup_row_hit(local_y) {
                        if self.highlighted_index != Some(item_index) {
                            self.highlighted_index = Some(item_index);
                        }
                        true
                    } else {
                        false
                    }
                }
                PointerEventKind::Scroll { delta_y, .. } => {
                    if !self.popup_open {
                        return false;
                    }
                    let max_scroll = self.max_scroll_row();
                    let rows = (-delta_y / ROW_HEIGHT).round() as isize;
                    let rows = if rows == 0 && delta_y != 0.0 {
                        if delta_y > 0.0 { -1 } else { 1 }
                    } else {
                        rows
                    };
                    self.popup_scroll_row = (self.popup_scroll_row as isize + rows)
                        .max(0)
                        .min(max_scroll as isize)
                        as usize;
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
        if matches!(
            self.tag_creation_mode,
            TagCreationMode::FreeFormOnly | TagCreationMode::Hybrid
        ) {
            self.inline_input.on_focus(_cx);
        }
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        self.in_capture = false;
        if matches!(
            self.tag_creation_mode,
            TagCreationMode::FreeFormOnly | TagCreationMode::Hybrid
        ) {
            self.inline_input.on_blur(_cx);
        }
        if self.popup_open {
            self.close_popup_commit();
        }
    }

    fn focusable(&self) -> bool {
        !matches!(self.policy, TagInputPolicy::ReadOnly)
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn wants_scroll(&self) -> bool {
        self.popup_open
    }

    fn capture_eligible(&self) -> bool {
        self.can_interact()
    }

    fn on_capture_enter(&mut self, _cx: &mut EventContext) {
        self.in_capture = true;
        match self.tag_creation_mode {
            TagCreationMode::FreeFormOnly => {
                self.active_zone = InternalZone::Inline;
                self.inline_input.on_capture_enter(_cx);
            }
            TagCreationMode::Hybrid => {
                self.active_zone = InternalZone::Inline;
                self.inline_input.on_capture_enter(_cx);
            }
            TagCreationMode::SelectOnly => {
                self.active_zone = InternalZone::List;
                if !self.popup_open {
                    self.open_popup();
                }
            }
        }
    }

    fn on_capture_escape(&mut self, _cx: &mut EventContext) -> bool {
        match self.active_zone {
            InternalZone::Filter => {
                if !self.filter_field.text().is_empty() {
                    self.filter_field.clear_document();
                    self.refilter();
                    true
                } else {
                    self.filter_field.on_capture_leave(_cx);
                    self.active_zone = InternalZone::List;
                    true
                }
            }
            InternalZone::List => {
                if self.popup_open {
                    self.close_popup_revert();
                }
                if self.tag_creation_mode == TagCreationMode::Hybrid {
                    true // stay in capture (now in Inline zone)
                } else {
                    false // SelectOnly: release capture
                }
            }
            InternalZone::Inline => {
                if !self.inline_input.text().is_empty() {
                    self.inline_input.clear_document();
                    true
                } else {
                    self.inline_input.on_capture_leave(_cx);
                    false // release capture
                }
            }
        }
    }

    fn on_capture_leave(&mut self, _cx: &mut EventContext) {
        self.in_capture = false;
        if self.popup_open {
            self.close_popup_commit();
        }
        if matches!(self.active_zone, InternalZone::Inline) {
            self.inline_input.on_capture_leave(_cx);
        }
        if matches!(self.active_zone, InternalZone::Filter) {
            self.filter_field.on_capture_leave(_cx);
        }
    }
}
