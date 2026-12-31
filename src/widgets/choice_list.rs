//! Retained single-choice offers using the stock ComboBox menu row owner.
//!
//! ```
//! use halcyon::{model::selection_resolver::OptionId, widgets::{choice_list::ChoiceList, combo_box::ChoiceMenuRow}};
//! let rows = [ChoiceMenuRow::Item { id: OptionId::from_raw(7), label: "Local", trailing: Some("LCL") }];
//! let mut list = ChoiceList::new(&rows)?.on_activate(|id| { let _requested = id; });
//! list.set_current(Some(OptionId::from_raw(7)))?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::{
    core::{
        event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind, PointerId, TouchHit, TouchTap, TouchTarget},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::selection_resolver::OptionId,
    utils::id::WidgetInternalId,
    widgets::combo_box::{ChoiceMenuError, ChoiceMenuRow, choice_rows::ChoiceRows},
};

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod touch_tests;

/// A refused controlled-current projection; the previous current value is intact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("choice identity {0:?} is absent from the offer")]
pub struct ChoiceListSelectionError(pub OptionId);

/// An ordinary in-flow, single-focus choice list with application-controlled value.
/// Activation requests an identity; it never changes the accepted value itself.
/// A qualified touch tap requests the same identity as pointer or keyboard input.
/// Touch Down, canceled gestures and ancestor scrolling never request a value.
pub struct ChoiceList {
    id:             WidgetInternalId,
    rows:           ChoiceRows,
    current:        Option<OptionId>,
    candidate:      Option<OptionId>,
    hover:          Option<OptionId>,
    offer_revision: u64,
    press:          Option<(PointerId, OptionId)>,
    size:           Size,
    focused:        bool,
    on_activate:    Option<Box<dyn FnMut(OptionId)>>,
}

impl ChoiceList {
    /// Copies and validates an offer using the same atomic projection as ComboBox.
    pub fn new(rows: &[ChoiceMenuRow<'_>]) -> Result<Self, ChoiceMenuError> {
        Ok(Self {
            id:             WidgetInternalId::new(),
            rows:           ChoiceRows::copy(rows)?,
            current:        None,
            candidate:      None,
            hover:          None,
            offer_revision: 0,
            press:          None,
            size:           Size::zero(),
            focused:        false,
            on_activate:    None,
        })
    }

    /// Installs the authored request callback. Replacing it retires an armed press.
    pub fn on_activate(mut self, callback: impl FnMut(OptionId) + 'static) -> Self {
        self.on_activate = Some(Box::new(callback));
        self.press = None;
        self
    }

    /// Atomically replaces the offer, retiring transient input and a removed current.
    /// Mounted callers report ordinary Layout invalidation after success.
    pub fn set_rows(&mut self, rows: &[ChoiceMenuRow<'_>]) -> Result<(), ChoiceMenuError> {
        let rows = ChoiceRows::copy(rows)?;
        let revision = self.offer_revision.checked_add(1).expect("choice offer revision exhausted");
        self.current = self.current.filter(|id| rows.contains(*id));
        self.rows = rows;
        self.candidate = None;
        self.hover = None;
        self.offer_revision = revision;
        self.press = None;
        Ok(())
    }

    /// Projects the accepted identity, or clears it. An absent identity is refused.
    /// Returns whether presentation changed; mounted callers invalidate Paint.
    pub fn set_current(&mut self, current: Option<OptionId>) -> Result<bool, ChoiceListSelectionError> {
        if let Some(id) = current
            && !self.rows.contains(id)
        {
            return Err(ChoiceListSelectionError(id));
        }
        let changed = self.current != current;
        self.current = current;
        Ok(changed)
    }

    /// Returns the application-projected accepted identity.
    pub fn current(&self) -> Option<OptionId> {
        self.current
    }

    /// Returns the transient navigation identity, independently of the current value.
    pub fn candidate(&self) -> Option<OptionId> {
        self.hover.or(self.candidate)
    }
    fn visible_row(row: RectF, visible: Option<RectF>) -> bool {
        visible.is_some_and(|clip| row.intersection(&clip).is_some() && row.y >= clip.y && row.bottom() <= clip.bottom())
    }

    fn request(&mut self, id: OptionId, visible: Option<RectF>) -> bool {
        if !self.rows.row_rect(id, self.size).is_some_and(|row| Self::visible_row(row, visible)) {
            return false;
        }

        if let Some(callback) = &mut self.on_activate {
            callback(id);
        }

        true
    }
}

impl WidgetDowncast for ChoiceList {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ChoiceList {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn focusable(&self) -> bool {
        true
    }
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let natural = self.rows.measure(cx);
        let size = constraints.constrain(natural);
        if size != self.size {
            self.press = None;
        }
        self.size = size;
        LayoutResult::fit(size)
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        cx.scene.begin_clip(rect, None);
        cx.scene.push_rect(rect, cx.theme.menu_surface(), 1, None);
        self.rows.paint(cx, rect, self.current, self.candidate());
        cx.scene
            .push_border_rect(rect, cx.theme.menu_edge(), super::menu_surface::DESKTOP_MENU_OUTLINE_WIDTH, 6, None);
        cx.scene.end_clip();
        if self.focused {
            cx.paint_control_focus(rect, 0.0, rect.height * 0.5, false, 7);
        }
    }
    fn on_focus(&mut self, cx: &mut EventContext) {
        self.focused = true;
        cx.invalidate_paint();
    }
    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, pointer: crate::core::event::PointerId, _: crate::core::event::CancellationReason) {
        if self.press.is_some_and(|(owner, _)| owner == pointer) {
            self.press = None;
            cx.invalidate_paint();
        }
    }
    fn on_blur(&mut self, cx: &mut EventContext) {
        self.focused = false;
        self.press = None;
        cx.release_pointer();
        cx.invalidate_paint();
    }
    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.hover = None;
        cx.invalidate_paint();
    }
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        let visible = cx.owner_visible_region();
        match event {
            Event::Pointer(pe) => {
                if self.press.is_some_and(|(pointer, _)| pointer != pe.id) {
                    return false;
                }

                let hit = visible
                    .filter(|clip| pe.local_pos.0 >= clip.x && pe.local_pos.0 < clip.right() && pe.local_pos.1 >= clip.y && pe.local_pos.1 < clip.bottom())
                    .and_then(|_| self.rows.hit(pe.local_pos, self.size))
                    .filter(|id| self.rows.row_rect(*id, self.size).is_some_and(|row| Self::visible_row(row, visible)));
                match pe.kind {
                    PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                        self.press = hit.map(|id| (pe.id, id));
                        self.hover = hit;
                        if self.press.is_some() {
                            cx.request_focus();
                            cx.capture_pointer(PointerButton::Primary);
                        }
                    }
                    PointerEventKind::Move => {
                        if self.press.is_some_and(|(_, id)| hit != Some(id)) {
                            self.press = None;
                            cx.release_pointer();
                        }
                        self.hover = hit;
                    }
                    PointerEventKind::Up if pe.button == Some(PointerButton::Primary) => {
                        let press = self.press.take();
                        cx.release_pointer();
                        if let Some((pointer, id)) = press
                            && pointer == pe.id
                            && hit == Some(id)
                        {
                            self.request(id, visible);
                        }
                    }
                    _ => return false,
                }
                cx.invalidate_paint();
                true
            }
            Event::Key(key) if key.is_down && self.focused => {
                if key.modifiers.ctrl || key.modifiers.alt || key.modifiers.meta || key.modifiers.shift {
                    return false;
                }

                // A held activation key produces only its first request.
                if key.is_repeat && matches!(key.key_code, KeyCode::Enter | KeyCode::Space) {
                    return true;
                }

                match key.key_code {
                    KeyCode::Down | KeyCode::Up => {
                        let forward = key.key_code == KeyCode::Down;
                        self.press = None;
                        cx.release_pointer();
                        self.hover = None;
                        self.candidate = self
                            .rows
                            .navigate(self.candidate.or(self.current), forward, self.size, |row| Self::visible_row(row, visible));
                    }
                    KeyCode::Enter | KeyCode::Space => {
                        if let Some(id) = self.candidate {
                            self.request(id, visible);
                        }
                    }
                    _ => return false,
                }
                cx.invalidate_paint();
                true
            }
            _ => false,
        }
    }

    fn touch_target(&self, hit: TouchHit) -> Option<TouchTarget> {
        RectF::new(0.0, 0.0, hit.size.width, hit.size.height)
            .contains(hit.local_position)
            .then(|| self.rows.hit((hit.local_position.x, hit.local_position.y), self.size))
            .flatten()
            .map(|id| TouchTarget::Item(id.raw()))
    }
    fn touch_target_revision(&self) -> Option<u64> {
        Some(self.offer_revision)
    }
    fn on_touch_tap(&mut self, cx: &mut EventContext, tap: TouchTap) -> bool {
        let TouchTarget::Item(raw) = tap.target else { return false };
        let id = OptionId::from_raw(raw);
        let visible = cx.owner_visible_region();
        if !visible.is_some_and(|clip| {
            tap.local_position.x >= clip.x && tap.local_position.x < clip.right() && tap.local_position.y >= clip.y && tap.local_position.y < clip.bottom()
        }) {
            return false;
        }

        if self.rows.hit((tap.local_position.x, tap.local_position.y), self.size) != Some(id) {
            return false;
        }

        let accepted = self.request(id, visible);
        if accepted {
            cx.request_focus();
            cx.invalidate_paint();
        }

        accepted
    }
}
