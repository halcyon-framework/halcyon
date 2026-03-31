// ============================================================================
// RFC-HAL-298: Widget Spotlight
// ============================================================================
//
// SpotlightManager lives as a local in run_ui_loop / App::run.
// `f` key in Navigation mode toggles spotlight for the focused widget.
// Scrim painted after normal tree paint; spotlighted widgets repainted
// at computed spotlight rects.

use crate::core::math::RectF;
use crate::utils::id::TreeWidgetId;

/// How spotlight fills the viewport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpotlightMode {
    /// ~85% of viewport with padding (default).
    Focus,
    /// 100% of viewport, edge-to-edge.
    FullScreen,
}

impl Default for SpotlightMode {
    fn default() -> Self {
        Self::Focus
    }
}

/// A single spotlighted widget.
#[derive(Debug, Clone, Copy)]
struct SpotlightEntry {
    widget_id: TreeWidgetId,
}

/// RFC-HAL-298: Manages which widgets are spotlighted and their layout.
#[derive(Debug)]
pub struct SpotlightManager {
    entries: Vec<SpotlightEntry>,
    mode: SpotlightMode,
}

impl SpotlightManager {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            mode: SpotlightMode::default(),
        }
    }

    /// Toggle spotlight for a single widget.
    /// If the widget is already the sole spotlight entry, exit spotlight.
    /// Otherwise, replace all entries with this single widget.
    pub fn toggle(&mut self, widget_id: TreeWidgetId) {
        if self.entries.len() == 1 && self.entries[0].widget_id == widget_id {
            self.entries.clear();
        } else {
            self.entries.clear();
            self.entries.push(SpotlightEntry { widget_id });
        }
    }

    /// Add a widget to the spotlight set (Shift+f for multi-widget).
    /// No-op if already spotlighted.
    pub fn add(&mut self, widget_id: TreeWidgetId) {
        if !self.entries.iter().any(|e| e.widget_id == widget_id) {
            self.entries.push(SpotlightEntry { widget_id });
        }
    }

    /// Exit spotlight entirely.
    pub fn exit(&mut self) {
        self.entries.clear();
    }

    /// Whether spotlight is currently active.
    pub fn is_active(&self) -> bool {
        !self.entries.is_empty()
    }

    /// Check if a specific widget is spotlighted.
    pub fn is_spotlighted(&self, widget_id: TreeWidgetId) -> bool {
        self.entries.iter().any(|e| e.widget_id == widget_id)
    }

    /// Return all spotlighted widget IDs.
    pub fn spotlighted_ids(&self) -> Vec<TreeWidgetId> {
        self.entries.iter().map(|e| e.widget_id).collect()
    }

    /// Compute spotlight rects for each entry within the given viewport.
    ///
    /// Layout rules:
    /// - 1 widget: fills the spotlight area (Focus = 85% centered, FullScreen = 100%)
    /// - 2 widgets: side-by-side with a small gap
    /// - 3+ widgets: grid layout
    pub fn compute_rects(&self, viewport: RectF) -> Vec<(TreeWidgetId, RectF)> {
        if self.entries.is_empty() {
            return Vec::new();
        }

        let (area, padding) = match self.mode {
            SpotlightMode::Focus => {
                let pad_x = viewport.width * 0.075;
                let pad_y = viewport.height * 0.075;
                (
                    RectF::new(
                        viewport.x + pad_x,
                        viewport.y + pad_y,
                        viewport.width - pad_x * 2.0,
                        viewport.height - pad_y * 2.0,
                    ),
                    8.0,
                )
            }
            SpotlightMode::FullScreen => (viewport, 0.0),
        };

        let n = self.entries.len();
        match n {
            1 => {
                vec![(self.entries[0].widget_id, area)]
            }
            2 => {
                let half_w = (area.width - padding) / 2.0;
                vec![
                    (
                        self.entries[0].widget_id,
                        RectF::new(area.x, area.y, half_w, area.height),
                    ),
                    (
                        self.entries[1].widget_id,
                        RectF::new(area.x + half_w + padding, area.y, half_w, area.height),
                    ),
                ]
            }
            _ => {
                // Grid layout: ceil(sqrt(n)) columns
                let cols = (n as f32).sqrt().ceil() as usize;
                let rows = (n + cols - 1) / cols;
                let cell_w = (area.width - padding * (cols as f32 - 1.0)) / cols as f32;
                let cell_h = (area.height - padding * (rows as f32 - 1.0)) / rows as f32;

                self.entries
                    .iter()
                    .enumerate()
                    .map(|(i, entry)| {
                        let col = i % cols;
                        let row = i / cols;
                        let x = area.x + col as f32 * (cell_w + padding);
                        let y = area.y + row as f32 * (cell_h + padding);
                        (entry.widget_id, RectF::new(x, y, cell_w, cell_h))
                    })
                    .collect()
            }
        }
    }
}

impl Default for SpotlightManager {
    fn default() -> Self {
        Self::new()
    }
}
