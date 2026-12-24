//! Painted column-configuration panel and its emitted commands.
//!
//! The facade supplies metadata/model borrows and applies commands after those
//! borrows end. This helper caches absolute hit geometry during nonempty Paint;
//! it does not mount a widget or own event routing, capture or model mutation.

use std::cell::Cell;

use crate::{
    core::{
        event::{Event, KeyCode, PointerButton, PointerEventKind},
        math::RectF,
        paint::{LAYER_OVERLAY, TextBackgroundSpan},
        widget::PaintContext,
        widget_tree::OverlayHitRegion,
    },
    utils::id::TreeWidgetId,
    widgets::tabular_view::{
        column::{ColumnId, ColumnModel, ColumnScrollDomain},
        column_config::ColumnMetaSnapshot,
    },
};

const OVERLAY_TEXT_LAYER: u32 = LAYER_OVERLAY + 2;

/// Row height for each column entry in the overlay panel.
const ROW_HEIGHT: f32 = 24.0;

/// Padding inside the panel.
const PANEL_PADDING: f32 = 4.0;

/// Width of the checkbox area.
const CHECKBOX_WIDTH: f32 = 20.0;

/// Width of pin indicator area.
const PIN_WIDTH: f32 = 20.0;

/// Width of arrow buttons area.
const ARROW_WIDTH: f32 = 32.0;

/// Height of the final Reset command row.
const BUTTON_ROW_HEIGHT: f32 = 28.0;

/// Commands emitted for facade-owned column mutation, reset or closure.
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnConfigAction {
    ToggleVisibility(ColumnId),
    MoveUp(ColumnId),
    MoveDown(ColumnId),
    // A neighboring snapshot row exists, but the model disallows the move.
    BlockedMove,
    PinLeft(ColumnId),
    PinRight(ColumnId),
    Unpin(ColumnId),
    ResetAll,
    Close,
}

/// Painted panel with cached absolute hit geometry and row hover.
///
/// The owner supplies current metadata/model state and applies emitted commands.
/// Empty Paint preserves the previous cache; this value is not a tree widget.
pub struct ColumnConfigOverlayPanel {
    // Absolute hit bounds and hover, plus legacy Paint-time row/offset caches.
    cached_panel_rect: Cell<RectF>,
    hovered_index:     Cell<Option<usize>>,
    cached_row_height: Cell<f32>,
    cached_offset_x:   Cell<f32>,
    cached_offset_y:   Cell<f32>,
}

impl ColumnConfigOverlayPanel {
    /// Starts without painted bounds or hover, with 24-unit rows and zero offsets.
    pub fn new() -> Self {
        Self {
            cached_panel_rect: Cell::new(RectF::new(0.0, 0.0, 0.0, 0.0)),
            hovered_index:     Cell::new(None),
            cached_row_height: Cell::new(ROW_HEIGHT),
            cached_offset_x:   Cell::new(0.0),
            cached_offset_y:   Cell::new(0.0),
        }
    }

    /// Paints a nonempty snapshot and refreshes the panel's absolute hit cache.
    ///
    /// `anchor` locates the panel in absolute coordinates. `widget_rect` supplies
    /// the origin for the retained legacy offsets, while hit testing uses the
    /// absolute panel rectangle. `model` supplies current reorder eligibility and
    /// `tree_widget_id` owns the registered overlay hit regions.
    ///
    /// Registers the fixed `100_000` by `100_000` dismissal rectangle and the panel
    /// region. An empty `snapshot` draws nothing and leaves the cache untouched.
    pub fn paint(
        &self,
        cx: &mut PaintContext,
        snapshot: &[ColumnMetaSnapshot],
        model: &ColumnModel,
        anchor: (f32, f32),
        tree_widget_id: TreeWidgetId,
        widget_rect: RectF,
    ) {
        if snapshot.is_empty() {
            return;
        }

        let font_size = cx.theme.typography.font_size;
        let list_colors = &cx.theme.colors.list;

        // Compute panel dimensions.
        let mut max_title_width: f32 = 0.0;
        for snap in snapshot {
            let (w, _) = cx.text_engine.measure(&snap.title, font_size);
            max_title_width = max_title_width.max(w);
        }

        let panel_width = PANEL_PADDING * 2.0 + CHECKBOX_WIDTH + max_title_width + 8.0 + PIN_WIDTH + ARROW_WIDTH;
        let panel_width = panel_width.max(180.0);
        let panel_height = PANEL_PADDING * 2.0 + (snapshot.len() as f32 * ROW_HEIGHT) + BUTTON_ROW_HEIGHT;

        // Publish the painted bounds and preserve the legacy row/offset caches.
        self.cached_row_height.set(ROW_HEIGHT);
        self.cached_offset_x.set(anchor.0 - widget_rect.x);
        self.cached_offset_y.set(anchor.1 - widget_rect.y);

        let panel_rect = RectF::new(anchor.0, anchor.1, panel_width, panel_height);
        self.cached_panel_rect.set(panel_rect);

        let owner = panel_rect;

        // Route dismissal through a fixed rectangle, not measured window bounds.
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect:       RectF::new(0.0, 0.0, 100_000.0, 100_000.0),
            owner_abs_rect: owner,
            widget_id:      tree_widget_id,
        });

        // Panel hits use the same owning widget.
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect:       panel_rect,
            owner_abs_rect: owner,
            widget_id:      tree_widget_id,
        });

        // A blank run carries the full-panel background one text layer below row glyphs.
        let bg_run = cx.text_engine.shape(" ", font_size);
        cx.scene.push_text_with_backgrounds(
            &bg_run,
            panel_rect.x,
            panel_rect.y,
            cx.theme.colors.surfaces.level2,
            vec![TextBackgroundSpan {
                x_offset: 0.0,
                y_offset: 0.0,
                width:    panel_rect.width,
                height:   panel_rect.height,
                color:    cx.theme.colors.surfaces.level2,
            }],
            OVERLAY_TEXT_LAYER - 1,
            None,
        );

        // Keep the separate border at its existing overlay layer.
        cx.scene.push_border_rect(panel_rect, cx.theme.colors.borders.default, 1.0, LAYER_OVERLAY, None);

        let hovered = self.hovered_index.get();

        // Paint column rows.
        for (i, snap) in snapshot.iter().enumerate() {
            let row_y = panel_rect.y + PANEL_PADDING + (i as f32 * ROW_HEIGHT);
            let row_rect = RectF::new(panel_rect.x + PANEL_PADDING, row_y, panel_width - PANEL_PADDING * 2.0, ROW_HEIGHT);

            // Paint visibility marks with checkbox geometry and palette.
            let cb_geom = &cx.theme.geometry.checkbox;
            let box_size = cb_geom.size;
            let check_x = row_rect.x + (CHECKBOX_WIDTH - box_size) / 2.0;
            let check_y = row_y + (ROW_HEIGHT - box_size) / 2.0;
            let check_rect = RectF::new(check_x, check_y, box_size, box_size);

            if snap.visible {
                // Checked: accent fill + white centered indicator.
                cx.scene.push_rect(check_rect, cx.theme.colors.accents.primary, OVERLAY_TEXT_LAYER, None);
                let dot_size = box_size * 0.4;
                let dot_x = check_x + (box_size - dot_size) / 2.0;
                let dot_y = check_y + (box_size - dot_size) / 2.0;
                let dot_rect = RectF::new(dot_x, dot_y, dot_size, dot_size);
                cx.scene
                    .push_rect(dot_rect, crate::core::paint::Color::from_srgb(1.0, 1.0, 1.0, 1.0), OVERLAY_TEXT_LAYER, None);
            } else {
                // Unchecked: content bg + default border.
                cx.scene.push_rect(check_rect, cx.theme.colors.surfaces.content, OVERLAY_TEXT_LAYER, None);
                cx.scene
                    .push_border_rect(check_rect, cx.theme.colors.borders.default, cb_geom.border_thickness, OVERLAY_TEXT_LAYER, None);
            }

            // Attach the row hover background to the title's text placement.
            let title_x = row_rect.x + CHECKBOX_WIDTH;
            let text_color = if snap.visible { cx.theme.colors.typography.primary } else { cx.theme.colors.typography.muted };
            let run = cx.text_engine.shape(&snap.title, font_size);
            let text_y = row_y + (ROW_HEIGHT - run.height) / 2.0;
            let mut title_backgrounds = Vec::new();
            if hovered == Some(i) {
                title_backgrounds.push(TextBackgroundSpan {
                    x_offset: row_rect.x - title_x,
                    y_offset: row_y - text_y,
                    width:    row_rect.width,
                    height:   ROW_HEIGHT,
                    color:    list_colors.row_hover,
                });
            }

            cx.scene
                .push_text_with_backgrounds(&run, title_x, text_y, text_color, title_backgrounds, OVERLAY_TEXT_LAYER, None);

            // Pin indicator.
            let pin_x = row_rect.x + row_rect.width - PIN_WIDTH - ARROW_WIDTH;
            let pin_label = match snap.domain {
                ColumnScrollDomain::PinnedLeft => "L",
                ColumnScrollDomain::PinnedRight => "R",
                ColumnScrollDomain::Scrollable => "",
            };
            if !pin_label.is_empty() {
                let pin_run = cx.text_engine.shape(pin_label, font_size);
                let pin_y = row_y + (ROW_HEIGHT - pin_run.height) / 2.0;
                cx.scene
                    .push_text_with_backgrounds(&pin_run, pin_x + 4.0, pin_y, cx.theme.colors.typography.secondary, Vec::new(), OVERLAY_TEXT_LAYER, None);
            }

            // Offer each direction only when the model allows its adjacent reorder.
            let arrow_x = row_rect.x + row_rect.width - ARROW_WIDTH;
            if model.adjacent_reorder_indices(snap.id, -1).is_some() {
                let up_run = cx.text_engine.shape("\u{25B2}", font_size * 0.7);
                let up_y = row_y + 2.0;
                cx.scene
                    .push_text_with_backgrounds(&up_run, arrow_x + 4.0, up_y, cx.theme.colors.typography.secondary, Vec::new(), OVERLAY_TEXT_LAYER, None);
            }
            if model.adjacent_reorder_indices(snap.id, 1).is_some() {
                let down_run = cx.text_engine.shape("\u{25BC}", font_size * 0.7);
                let down_y = row_y + ROW_HEIGHT - 12.0;
                cx.scene.push_text_with_backgrounds(
                    &down_run,
                    arrow_x + 4.0,
                    down_y,
                    cx.theme.colors.typography.secondary,
                    Vec::new(),
                    OVERLAY_TEXT_LAYER,
                    None,
                );
            }
        }

        // Paint the Reset caption for the final command row.
        let button_y = panel_rect.y + PANEL_PADDING + (snapshot.len() as f32 * ROW_HEIGHT);
        let reset_run = cx.text_engine.shape("Reset", font_size);
        let reset_y = button_y + (BUTTON_ROW_HEIGHT - reset_run.height) / 2.0;
        cx.scene.push_text_with_backgrounds(
            &reset_run,
            panel_rect.x + PANEL_PADDING + 4.0,
            reset_y,
            cx.theme.colors.typography.secondary,
            Vec::new(),
            OVERLAY_TEXT_LAYER,
            None,
        );
    }

    /// Interprets an event against cached absolute bounds and the current snapshot.
    ///
    /// Escape requests closure on either key edge. Pointer handling requires
    /// nonzero cached bounds and uses fixed 24-unit rows from `snapshot`.
    /// The caller retains phase routing and releases model borrows before applying
    /// the returned command; this method mutates only local hover.
    pub fn handle_event(&self, event: &Event, snapshot: &[ColumnMetaSnapshot], model: &ColumnModel) -> Option<ColumnConfigAction> {
        match event {
            Event::Key(ke) => {
                if ke.key_code == KeyCode::Escape {
                    return Some(ColumnConfigAction::Close);
                }
                None
            }
            Event::Pointer(pe) => {
                let panel = self.cached_panel_rect.get();
                if panel.width == 0.0 || panel.height == 0.0 {
                    return None;
                }

                let local_x = pe.global_pos.0 - panel.x;
                let local_y = pe.global_pos.1 - panel.y;

                // Only outside Primary Down closes; other outside input leaves hover intact.
                if local_x < 0.0 || local_y < 0.0 || local_x > panel.width || local_y > panel.height {
                    if pe.kind == PointerEventKind::Down && pe.button == Some(PointerButton::Primary) {
                        return Some(ColumnConfigAction::Close);
                    }
                    return None;
                }

                // Classify content rows and the final Reset row in panel-local coordinates.
                let content_y = local_y - PANEL_PADDING;
                let row_area_height = snapshot.len() as f32 * ROW_HEIGHT;

                match pe.kind {
                    PointerEventKind::Move => {
                        // Only in-panel movement changes hover; outside moves returned earlier.
                        if content_y >= 0.0 && content_y < row_area_height {
                            let index = (content_y / ROW_HEIGHT) as usize;
                            if index < snapshot.len() {
                                self.hovered_index.set(Some(index));
                            }
                        } else {
                            self.hovered_index.set(None);
                        }
                        None
                    }
                    PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                        // Reset takes precedence over column hit regions.
                        if content_y >= row_area_height && content_y < row_area_height + BUTTON_ROW_HEIGHT {
                            return Some(ColumnConfigAction::ResetAll);
                        }

                        // Resolve a current row before choosing its arrow, pin or visibility intent.
                        if content_y >= 0.0 && content_y < row_area_height {
                            let index = (content_y / ROW_HEIGHT) as usize;
                            if index < snapshot.len() {
                                let snap = &snapshot[index];
                                let content_x = local_x - PANEL_PADDING;
                                let row_width = panel.width - PANEL_PADDING * 2.0;

                                if content_x > row_width - ARROW_WIDTH {
                                    let up = content_y.rem_euclid(ROW_HEIGHT) < ROW_HEIGHT / 2.0;
                                    let step = if up { -1 } else { 1 };

                                    // Snapshot bounds precede the model's locked-position eligibility.
                                    if index.checked_add_signed(step)? >= snapshot.len() {
                                        return None;
                                    }

                                    return Some(if model.adjacent_reorder_indices(snap.id, step).is_none() {
                                        ColumnConfigAction::BlockedMove
                                    } else if up {
                                        ColumnConfigAction::MoveUp(snap.id)
                                    } else {
                                        ColumnConfigAction::MoveDown(snap.id)
                                    });
                                }

                                // Panel pin hits cycle through left, right and scrollable domains.
                                if content_x > row_width - ARROW_WIDTH - PIN_WIDTH && content_x <= row_width - ARROW_WIDTH {
                                    return match snap.domain {
                                        ColumnScrollDomain::Scrollable => Some(ColumnConfigAction::PinLeft(snap.id)),
                                        ColumnScrollDomain::PinnedLeft => Some(ColumnConfigAction::PinRight(snap.id)),
                                        ColumnScrollDomain::PinnedRight => Some(ColumnConfigAction::Unpin(snap.id)),
                                    };
                                }

                                // Checkbox and title hits emit the same visibility intent.
                                return Some(ColumnConfigAction::ToggleVisibility(snap.id));
                            }
                        }

                        None
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}
