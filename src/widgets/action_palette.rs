//! Retained query editing and result presentation for the action palette.
//!
//! SPEC-HAL-020 and its HAL020A–D contracts separate action presentation,
//! bindings, contextual admission and execution. [`ActionPalette`] stores an
//! explicitly edited query and the results of its last search. Its public
//! [`update_search`](ActionPalette::update_search) method uses the legacy registry
//! search; the modal instead supplies managed action projections.
//!
//! [`ActionPaletteModal`](crate::core::action_palette_modal::ActionPaletteModal)
//! owns chooser input and submits a selected activation token. This widget neither
//! observes registry changes automatically nor executes a stored [`ActionId`].

use crate::{
    core::{
        event::{Event, EventPhase},
        icon::IconId,
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::LAYER_CONTENT,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    runtime::actions::{Action, ActionActivationToken, ActionAvailability, ActionId, ActionMark, ActionProjection, ActionRegistry},
    utils::id::WidgetInternalId,
};

/// Retained search query, stored result rows and bounded selection.
///
/// The query cursor is a UTF-8 byte offset moved on Unicode scalar boundaries.
/// Editing helpers only update local state and the search latch: callers must run
/// a search and request any necessary tree invalidation. The legacy
/// [`update_search`](Self::update_search) path stores registry observations; the
/// managed modal path displays the current projected availability and activation
/// tokens. A selected [`ActionId`] alone does not authorize contextual execution.
pub struct ActionPalette {
    id:     WidgetInternalId,
    query:  String,
    cursor: usize,

    // The last explicit search owns these parallel rows. Legacy results have
    // no projection indices; managed rows index the copied projections.
    result_names:       Vec<String>,
    result_ids:         Vec<ActionId>,
    projections:        Vec<ActionProjection>,
    result_projections: Vec<usize>,

    // Layout supplies row geometry; selection derives the visible window.
    visible_rows:   usize,
    results_offset: f32,
    selected:       usize,

    // Query edits latch an explicit search, not widget-tree invalidation.
    needs_search: bool,
}

impl ActionPalette {
    /// Creates an empty, unmeasured palette with a pending initial search.
    ///
    /// The query, byte cursor and stored results start empty, selection starts at zero,
    /// and visible-row geometry is populated by Layout. Construction does not open a
    /// modal, bind input or populate results.
    pub fn new() -> Self {
        Self {
            id:                 WidgetInternalId::new(),
            query:              String::new(),
            cursor:             0,
            result_names:       Vec::new(),
            result_ids:         Vec::new(),
            projections:        Vec::new(),
            result_projections: Vec::new(),
            visible_rows:       0,
            results_offset:     0.0,
            selected:           0,
            needs_search:       true,
        }
    }

    /// Refreshes stored rows through the legacy [`ActionRegistry::search`] path
    /// when query editing has marked a search necessary.
    ///
    /// Replaces captions and IDs, appends each preferred binding's display text where
    /// present, clears managed row indices and clamps selection. A registry mutation
    /// alone does not schedule another search. This path does not apply the modal's
    /// managed eligibility projection, and its stored IDs are not execution credentials.
    pub fn update_search(&mut self, registry: &ActionRegistry) {
        if !self.needs_search {
            return;
        }

        // Legacy search retains the registry's ranking and query threshold.
        let mut buf: Vec<&Action> = Vec::new();
        registry.search(&self.query, &mut buf);

        // Replace the previous search snapshot; no managed row index survives.
        self.result_names.clear();
        self.result_ids.clear();
        self.result_projections.clear();

        for action in buf {
            let display = if let Some(binding) = registry.binding_registry.preferred_binding(action.id) {
                format!("{} ({})", action.name, binding.shortcut().to_display_string())
            } else {
                action.name.to_string()
            };

            self.result_names.push(display);
            self.result_ids.push(action.id);
        }

        // Keep legacy selection within the replaced rows, or zero when empty.
        if !self.result_names.is_empty() {
            self.selected = self.selected.min(self.result_names.len() - 1);
        } else {
            self.selected = 0;
        }

        self.needs_search = false;
    }

    // Only a changed projection refreshes rows; disappearing tokens stay unselected.
    pub(crate) fn set_action_projections(&mut self, projections: &[ActionProjection]) -> bool {
        if self.projections == projections {
            return false;
        }

        let selected = self.selected_projection().map(|p| p.activation);
        self.projections.clear();
        self.projections.extend_from_slice(projections);
        self.needs_search = true;
        self.search_projections();

        // Preserve the exact activation, not an index reused by another row.
        if let Some(token) = selected {
            self.selected = self
                .result_projections
                .iter()
                .position(|&i| self.projections[i].activation == token)
                .unwrap_or(usize::MAX);
        }

        true
    }

    pub(crate) fn search_projections(&mut self) {
        if !self.needs_search {
            return;
        }

        self.result_projections.clear();
        self.result_ids.clear();
        self.result_names.clear();

        // Managed eligibility hides Hidden rows but retains Disabled choices.
        let mut matches = self
            .projections
            .iter()
            .enumerate()
            .filter_map(|(index, action)| {
                if action.facts.availability == ActionAvailability::Hidden {
                    return None;
                }

                let score = if self.query.chars().count() < 2 {
                    let query = self.query.to_lowercase();

                    if action.label.to_lowercase().contains(&query) || action.description.to_lowercase().contains(&query) {
                        1
                    } else {
                        0
                    }
                } else {
                    2 * ActionRegistry::fuzzy_score(&self.query, &action.label) + ActionRegistry::fuzzy_score(&self.query, &action.description)
                };

                (score > 0).then_some((index, score))
            })
            .collect::<Vec<_>>();

        // Stable sorting preserves projection order for equal scores.
        matches.sort_by_key(|&(_, score)| std::cmp::Reverse(score));
        for (index, _) in matches.into_iter().take(20) {
            let action = &self.projections[index];
            self.result_projections.push(index);
            self.result_ids.push(action.action);
            self.result_names.push(action.label.clone());
        }

        self.selected = self.selected.min(self.result_names.len().saturating_sub(1));
        self.needs_search = false;
    }

    fn selected_projection(&self) -> Option<&ActionProjection> {
        self.result_projections.get(self.selected).map(|&i| &self.projections[i])
    }

    // Release qualification needs the row, exact activation and current Enabled fact.
    pub(crate) fn selected_row(&self) -> Option<(usize, ActionActivationToken, bool)> {
        let projection = self.selected_projection()?;
        Some((self.selected, projection.activation, projection.facts.availability == ActionAvailability::Enabled))
    }

    /// Replaces the query, moves its byte cursor to the end and marks search needed.
    ///
    /// Stored rows remain unchanged until an explicit search. This method neither
    /// searches nor invalidates the widget tree.
    pub fn set_query(&mut self, s: String) {
        self.cursor = s.len();
        self.query = s;
        self.needs_search = true;
    }

    /// Inserts `ch` verbatim at the byte cursor and marks search needed.
    ///
    /// The cursor advances by the scalar's UTF-8 length. Control-character filtering,
    /// input admission, searching and tree invalidation belong to the caller.
    pub fn on_text_input(&mut self, ch: char) {
        self.query.insert(self.cursor, ch);
        self.cursor += ch.len_utf8();
        self.needs_search = true;
    }

    /// Removes the Unicode scalar before the cursor and marks search needed.
    ///
    /// At the beginning this is a no-op. Deletion uses scalar boundaries rather than
    /// grapheme clusters and does not search or invalidate the widget tree.
    pub fn on_backspace(&mut self) {
        if self.cursor > 0 {
            self.on_move_left();
            self.query.remove(self.cursor);
            self.needs_search = true;
        }
    }

    /// Removes the Unicode scalar at the cursor and marks search needed.
    ///
    /// At the end this is a no-op. The byte cursor stays in place; searching and tree
    /// invalidation remain explicit caller work.
    pub fn on_delete(&mut self) {
        if self.cursor < self.query.len() {
            self.query.remove(self.cursor);
            self.needs_search = true;
        }
    }

    /// Moves the byte cursor to the previous Unicode scalar boundary.
    ///
    /// At the beginning this is a no-op. It does not change results or the search latch.
    pub fn on_move_left(&mut self) {
        if self.cursor > 0 {
            self.cursor = self.query[..self.cursor].char_indices().next_back().expect("nonempty query prefix").0;
        }
    }

    /// Moves the byte cursor past the next Unicode scalar.
    ///
    /// At the end this is a no-op. It does not change results or the search latch.
    pub fn on_move_right(&mut self) {
        if self.cursor < self.query.len() {
            self.cursor += self.query[self.cursor..].chars().next().expect("nonempty query suffix").len_utf8();
        }
    }

    /// Moves selection toward the previous stored row without wrapping.
    ///
    /// A missing managed selection (`usize::MAX`) recovers to the last row index;
    /// otherwise selection stops at zero. Disabled rows are not skipped.
    pub fn on_move_up(&mut self) {
        if self.selected == usize::MAX {
            self.selected = self.result_names.len().saturating_sub(1);
        } else if self.selected > 0 {
            self.selected -= 1;
        }
    }

    /// Moves selection toward the next stored row without wrapping.
    ///
    /// A missing managed selection (`usize::MAX`) recovers to zero; otherwise selection
    /// stops at the final row. Disabled rows are not skipped.
    pub fn on_move_down(&mut self) {
        if self.selected == usize::MAX {
            self.selected = 0;
        } else if self.selected + 1 < self.result_names.len() {
            self.selected += 1;
        }
    }

    /// Returns the stored selection only when it indexes a current result row.
    ///
    /// Returns `None` for empty results or a managed selection whose activation
    /// disappeared. This is not an eligibility check.
    pub fn selected_index(&self) -> Option<usize> {
        if self.selected < self.result_names.len() { Some(self.selected) } else { None }
    }

    /// Copies the [`ActionId`] at the stored selection, if present.
    ///
    /// The ID identifies an observed result. It does not validate current availability,
    /// provider, subject or activation context, and is not an execution credential.
    pub fn selected_action_id(&self) -> Option<ActionId> {
        self.result_ids.get(self.selected).copied()
    }

    /// Selects `idx` when it indexes a stored row; ignores an out-of-range index.
    ///
    /// Does not filter Disabled rows, execute an action or invalidate the widget tree.
    pub fn set_selected(&mut self, idx: usize) {
        if idx < self.result_names.len() {
            self.selected = idx;
        }
    }

    // Derive a visible window from selection and the last Layout capacity.
    fn first_visible_result(&self) -> usize {
        self.selected
            .min(self.result_names.len().saturating_sub(1))
            .saturating_sub(self.visible_rows.saturating_sub(1))
            .min(self.result_names.len().saturating_sub(self.visible_rows))
    }

    /// Queries a result index using cached Layout geometry and the current row window.
    ///
    /// `point` and `palette_rect` must use the same coordinate system. The point must
    /// be inside the supplied palette rectangle and below the cached result origin.
    /// Rows occupy 30-unit hit bands across the palette width, including horizontal
    /// padding and the gaps below their 28-unit painted rectangles. Only current,
    /// visible rows return `Some`; other points return `None`.
    ///
    /// This query does not select, close the modal or execute an action.
    pub fn hit_row(&self, point: crate::core::math::Point, palette_rect: RectF) -> Option<usize> {
        let results_y = palette_rect.y + self.results_offset;
        let row_height = 30.0; // UNMAPPED: component-specific

        // Hit qualification: reject points outside the palette rectangle.
        if !palette_rect.contains(point) {
            return None;
        }

        // Hit qualification: exclude the query band above the cached row origin.
        if point.y < results_y {
            return None;
        }

        // Resolve the hit band within the selection-derived visible window.
        let relative_y = point.y - results_y;
        let row = (relative_y / row_height) as usize;
        let row_idx = self.first_visible_result() + row;

        // A hit must address both a visible band and an existing result.
        if row < self.visible_rows && row_idx < self.result_names.len() { Some(row_idx) } else { None }
    }
}

impl WidgetDowncast for ActionPalette {
    /// Borrows this concrete palette for checked immutable widget downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Borrows this concrete palette for checked mutable widget downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ActionPalette {
    /// Measures theme palette dimensions within `constraints` and caches row geometry.
    ///
    /// Stores the result origin and visible-row capacity using 30-unit row spacing.
    /// The returned allocation reports no overflow.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let width = cx.theme.geometry.palette.width.clamp(constraints.min_width, constraints.max_width);
        let height = cx.theme.geometry.palette.height.clamp(constraints.min_height, constraints.max_height);

        // Cache the same row bands used by painting and hit testing.
        self.results_offset = cx.theme.padding.l * 2.0 + 30.0;
        self.visible_rows = (((height - self.results_offset).max(0.0) + 2.0) / 30.0).floor() as usize;

        LayoutResult::fit(Size::new(width, height))
    }

    /// Paints the stored query and visible result window with current theme colors.
    ///
    /// Uses fixed 16-unit text, 30-unit row spacing and 28-unit row faces. Managed rows
    /// share mark/icon columns, show current Disabled foreground and reserve shortcut
    /// hints beside clipped labels. Painting does not run search or edit the query.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let padding_l = cx.theme.padding.l;
        let padding_m = cx.theme.padding.m;
        let spacing_s = cx.theme.spacing.s;

        // Background
        cx.scene.push_rect(rect, cx.theme.colors.surfaces.content, 0, None);

        // Search input area (top section)
        let input_height = 30.0;
        let input_rect = RectF::new(rect.x + padding_l, rect.y + padding_l, rect.width - padding_l * 2.0, input_height);
        cx.scene.push_rect(input_rect, cx.theme.colors.surfaces.base0, 1, None);

        // Query and result text share the existing fixed text size.
        let text_size = 16.0;
        let text_color = cx.theme.colors.typography.primary;

        if !self.query.is_empty() {
            let run = cx.text_engine.shape(&self.query, text_size);
            cx.text_engine
                .draw(&run, input_rect.x + padding_m, input_rect.y + padding_m, text_color, LAYER_CONTENT + 1, cx.scene);
        }

        // Results area (below input)
        let results_y = input_rect.y + input_rect.height + padding_l;
        let row_height = 30.0;
        let has_mark = self.result_projections.iter().any(|&i| self.projections[i].facts.mark != ActionMark::None);
        let has_icon = self.result_projections.iter().any(|&i| self.projections[i].icon.is_some());
        let first = self.first_visible_result();

        for (row, (idx, result_name)) in self.result_names.iter().enumerate().skip(first).take(self.visible_rows).enumerate() {
            let row_y = results_y + (row as f32 * row_height);
            let row_rect = RectF::new(rect.x + padding_l, row_y, rect.width - padding_l * 2.0, row_height - 2.0);

            // Highlight selected row
            if idx == self.selected {
                cx.scene.push_rect(row_rect, cx.theme.colors.surfaces.level2, 2, None);
            }

            let projection = self.result_projections.get(idx).map(|&i| &self.projections[i]);
            let row_color = if projection.is_some_and(|p| p.facts.availability != ActionAvailability::Enabled) {
                cx.theme.colors.typography.muted
            } else {
                text_color
            };
            let mark = match projection.map(|p| p.facts.mark) {
                Some(ActionMark::On) => Some(IconId::CHECK),
                Some(ActionMark::Mixed) => Some(IconId::MINUS),
                _ => None,
            };
            let mut x = row_rect.x + padding_m;
            for (slot, icon) in [(has_mark, mark), (has_icon, projection.and_then(|p| p.icon))] {
                if slot {
                    if let Some(icon) = icon.and_then(|id| cx.icon_registry.get_for_size(id, text_size)) {
                        cx.scene
                            .push_icon(icon, x, row_rect.center().y - text_size * 0.5, text_size, row_color, LAYER_CONTENT + 1);
                    }
                    x += text_size + spacing_s;
                }
            }

            // Reserve the effective hint before clipping the result caption.
            let hint = projection
                .and_then(|p| p.shortcut)
                .map(|shortcut| cx.text_engine.shape(&shortcut.to_display_string(), text_size));
            let right = row_rect.right() - padding_m;
            let hint_width = hint.as_ref().map_or(0.0, |run| run.width + spacing_s);

            cx.scene
                .begin_clip(RectF::new(x, row_rect.y, (right - hint_width - x).max(0.0), row_rect.height), None);
            let name_run = cx.text_engine.shape(result_name, text_size);
            cx.text_engine
                .draw(&name_run, x, row_rect.y + spacing_s, row_color, LAYER_CONTENT + 1, cx.scene);
            cx.scene.end_clip();

            if let Some(run) = hint {
                cx.text_engine
                    .draw(&run, right - run.width, row_rect.y + spacing_s, row_color, LAYER_CONTENT + 1, cx.scene);
            }
        }
    }

    /// Declines widget events by returning `false`.
    ///
    /// The modal Screen owns chooser input and explicitly calls this palette's editing
    /// and navigation helpers.
    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    /// Returns this retained widget's stable internal identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Declares a focus scope for the mounted palette subtree.
    ///
    /// This flag does not open a modal, assign focus, acquire capture or execute actions.
    fn is_focus_scope(&self) -> bool {
        true
    }
}

impl Default for ActionPalette {
    /// Creates the same empty, search-pending palette as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}
