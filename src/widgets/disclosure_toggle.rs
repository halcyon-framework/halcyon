//! Crate-private retained disclosure interaction for tree-owned children.
//!
//! This public module exports no public toggle type. Its `DisclosureToggle`
//! paints a boxed plus/minus projection and sends a parent-supplied request on
//! eligible pointer input. TreeView and PropertyEditor retain topology authority
//! through their existing intent funnels and reconcile real children by logical
//! node keys. The constructor creates an opaque widget identity; parent reuse,
//! rather than a numeric derivation from that key, preserves child identity.
//!
//! Existing SPEC-HAL-021 animation ownership governs the local visual transitions.
//! The passive SPEC-HAL-224 indicator is a separate primitive; its contract does
//! not define this retained widget's interaction or box recipe.

use std::{any::Any, cell::Cell};

use crate::{
    core::{
        animation::{Animation, Easing, TransitionHandle},
        event::{Event, EventPhase, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        paint::{Color, LAYER_CONTENT, RoundedCorners},
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
    },
    utils::id::WidgetInternalId,
};

/// Logical inset from the box border to the plus/minus sign strokes.
const SIGN_INSET: f32 = 3.0;

/// Local visual interaction phase, independent of the parent's expansion state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToggleState {
    /// Resting phase, also entered when a pressed pointer moves outside bounds.
    Idle,

    /// Hover phase entered by the existing hover lifecycle when not pressed.
    Hovered,

    /// Primary-down visual phase; it is not a prerequisite for the current Up path.
    Pressed,
}

/// Retained plus/minus request widget reconciled by its parent's logical-node map.
///
/// Parent reuse supplies stable real-child lifetime; each new instance receives
/// a generated opaque [`WidgetInternalId`], not a row-index or node-key identity.
/// The stored `expanded` flag is only the parent's display projection. Requests
/// enter the existing topology/permission funnel, then the parent reconciles it.
///
/// Only Target-phase pointer events are handled. Primary Down, DoubleClick and
/// TripleClick set the local pressed phase and capture. Move checks bounds only
/// while locally pressed; moving outside clears that visual phase. Primary Up
/// inside invokes the installed request and invalidates Layout without checking
/// a previous Pressed phase. Up then resets local pressed visuals even outside.
/// It never flips `expanded` and makes no explicit capture-release call here.
///
/// This widget keeps the default nonfocusable policy and supplies no keyboard or
/// blur override. Its local visual samples use existing animation handles and the
/// paint-mutation guard; they are not domain expansion state.
pub(crate) struct DisclosureToggle {
    /// Generated identity of this real child, retained when the parent reuses it.
    id: WidgetInternalId,

    /// Parent-projected expansion flag used only to choose the painted sign.
    expanded: bool,

    /// Synchronous parent request invoked by an eligible primary Up inside bounds.
    on_toggle: Option<Box<dyn FnMut()>>,

    /// Local visual phase; it does not acknowledge a topology transition.
    state: ToggleState,

    /// Constraint maxima copied by Layout for the existing local inside checks.
    layout_bounds: Size,

    /// Latest hover progress, with guarded paint sampling and event-time fallbacks.
    hover_t: Cell<f32>,

    /// Existing hover transition handle, cleared if its sample becomes unavailable.
    hover_anim: Cell<Option<TransitionHandle>>,

    /// Latest pressed progress, with guarded paint sampling and event-time fallbacks.
    pressed_t: Cell<f32>,

    /// Existing pressed transition handle, cleared if its sample becomes unavailable.
    pressed_anim: Cell<Option<TransitionHandle>>,
}

impl DisclosureToggle {
    /// Creates an opaque identity and stores the initial expansion projection.
    ///
    /// The instance starts idle, with zero bounds/progress and no callback or
    /// animation handles. Parent keyed reconciliation, rather than this constructor,
    /// decides whether an existing real child is reused for a logical node.
    pub fn new(expanded: bool) -> Self {
        Self {
            id: WidgetInternalId::new(),
            expanded,
            on_toggle: None,
            state: ToggleState::Idle,
            layout_bounds: Size::zero(),
            hover_t: Cell::new(0.0),
            hover_anim: Cell::new(None),
            pressed_t: Cell::new(0.0),
            pressed_anim: Cell::new(None),
        }
    }

    /// Installs the parent's synchronous expansion-request callback.
    ///
    /// The existing Target primary-Up-inside path calls it without requiring a
    /// prior Pressed phase. The callback requests topology work through its parent;
    /// this widget neither applies that work nor flips its projected display flag.
    pub fn on_toggle<F: FnMut() + 'static>(mut self, f: F) -> Self {
        self.on_toggle = Some(Box::new(f));
        self
    }

    /// Stores the parent's current display projection without requesting work.
    ///
    /// This directly assigns the flag; it invokes no callback or invalidation.
    /// The parent retains topology, reconciliation and ordinary invalidation.
    pub fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
    }
}

impl Widget for DisclosureToggle {
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[crate::core::widget_tree::NodeId]) -> LayoutResult {
        // Parents supply tight finite bounds. This path forwards maxima without
        // intrinsic sizing or an additional finiteness check.
        self.layout_bounds = Size::new(constraints.max_width, constraints.max_height);
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[crate::core::widget_tree::NodeId]) {
        // HAL021: Sample both existing visual handles under the paint-mutation
        // guard. A missing sample clears only its corresponding local handle.
        {
            let _allow = crate::core::rect_authority::AllowPaintMutationGuard::enter();
            crate::core::rect_authority::assert_paint_mutation_authorized("DisclosureToggle::paint: hover_t/pressed_t");

            if let Some(handle) = self.hover_anim.get() {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    self.hover_t.set(value);
                } else {
                    self.hover_anim.set(None);
                }
            }

            if let Some(handle) = self.pressed_anim.get() {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    self.pressed_t.set(value);
                } else {
                    self.pressed_anim.set(None);
                }
            }
        }

        // The sign and fallback border keep the list-palette blend, independently
        // of the optional mechanical material recipe.
        let bg = cx.theme.colors.list.row_background;
        let fg = cx.theme.colors.list.text;
        let t = 0.75_f32;
        let color = Color {
            r: bg.r + (fg.r - bg.r) * t,
            g: bg.g + (fg.g - bg.g) * t,
            b: bg.b + (fg.b - bg.b) * t,
            a: 1.0,
        };

        // Choose the existing odd logical box extent to center the plus sign.
        let raw = (rect.height * 0.5).floor().clamp(9.0, 13.0);
        let box_size = if raw as i32 % 2 == 0 { raw - 1.0 } else { raw };

        // Center in the logical widget rect, then project onto the scene's grid.
        let sf = cx.scene.scale_factor();
        let bx = snap_to_physical(rect.x + (rect.width - box_size) * 0.5, sf);
        let by = snap_to_physical(rect.y + (rect.height - box_size) * 0.5, sf);

        // Cover the guides inside the current disclosure box.
        let plate = RectF::new(bx, by, box_size, box_size);
        let hover_alpha = if self.state == ToggleState::Pressed { 0.0 } else { self.hover_t.get() };
        let recipe = cx.theme.data_view_disclosure_recipe(hover_alpha, self.pressed_t.get());
        let mechanical = recipe.is_some();
        let radius = 1.5_f32.min(box_size * 0.5);

        if let Some(recipe) = recipe {
            cx.scene
                .push_rounded_rect(plate, recipe.edge, RoundedCorners::uniform(radius), LAYER_CONTENT, None);

            let px = cx.one_px();
            for (index, gradient) in [&recipe.inner_edge, &recipe.face].into_iter().enumerate() {
                let inset = px * (index as f32 + 1.0);

                if box_size > 2.0 * inset {
                    cx.scene
                        .push_gradient_rect(plate.expand(-inset), (radius - inset).max(0.0), gradient, LAYER_CONTENT + index as u32 + 1, None);
                }
            }
        } else {
            cx.scene.push_rect(plate, bg, LAYER_CONTENT, None);

            let bw = 1.0;
            for edge in [
                RectF::new(bx, by, box_size, bw),
                RectF::new(bx, by + box_size - bw, box_size, bw),
                RectF::new(bx, by, bw, box_size),
                RectF::new(bx + box_size - bw, by, bw, box_size),
            ] {
                cx.scene.push_rect(edge, color, LAYER_CONTENT, None);
            }
        }

        // Pressed visuals suppress the hover overlay without changing its sample.
        for (index, (progress, tint, max_alpha)) in [
            (self.pressed_t.get(), Color::BLACK, cx.theme.styles.pressed.max_alpha),
            (hover_alpha, Color::WHITE, cx.theme.styles.hover.max_alpha),
        ]
        .into_iter()
        .enumerate()
        {
            if progress > 0.001 && !(mechanical && cx.theme.is_dark()) {
                let color = tint.with_alpha(progress * progress * max_alpha);

                if mechanical {
                    cx.scene
                        .push_rounded_rect(plate, color, RoundedCorners::uniform(radius), LAYER_CONTENT + 3 + index as u32, None);
                } else {
                    cx.scene.push_rect(plate, color, LAYER_CONTENT, None);
                }
            }
        }

        // Both expansion projections share the horizontal stroke and glyph layer.
        let center = (box_size * 0.5).floor();
        let h_x = bx + SIGN_INSET;
        let h_y = snap_to_physical(by + center, sf);
        let h_w = box_size - SIGN_INSET * 2.0;
        let glyph_layer = LAYER_CONTENT + if mechanical { 5 } else { 0 };

        cx.scene.push_rect(RectF::new(h_x, h_y, h_w, 1.0), color, glyph_layer, None);

        // The collapsed projection adds the vertical stroke without topology work.
        if !self.expanded {
            let v_x = snap_to_physical(bx + center, sf);
            let v_y = by + SIGN_INSET;
            let v_h = box_size - SIGN_INSET * 2.0;
            cx.scene.push_rect(RectF::new(v_x, v_y, 1.0, v_h), color, glyph_layer, None);
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // This widget's own input path acts only at the routed target.
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }

                    self.state = ToggleState::Pressed;
                    if let Some(button) = pe.button {
                        cx.capture_pointer(button);
                    }

                    // HAL021: Start the existing 35ms pressed-in visual transition.
                    let anim = Animation {
                        from:     self.pressed_t.get(),
                        to:       1.0,
                        duration: 0.035,
                        easing:   Easing::EaseOut,
                    };

                    if let Some(handle) = cx.start_animation(anim) {
                        self.pressed_anim.set(Some(handle));
                    } else {
                        self.pressed_t.set(1.0);
                        self.pressed_anim.set(None);
                    }

                    true
                }
                PointerEventKind::Move => {
                    if self.state == ToggleState::Pressed {
                        let (local_x, local_y) = pe.local_pos;
                        let inside = local_x >= 0.0 && local_x <= self.layout_bounds.width && local_y >= 0.0 && local_y <= self.layout_bounds.height;

                        if inside {
                            self.state = ToggleState::Pressed;
                        } else {
                            self.state = ToggleState::Idle;

                            // Leaving clears local pressed visuals with the existing
                            // 50ms transition; it does not request topology work.
                            let anim = Animation {
                                from:     self.pressed_t.get(),
                                to:       0.0,
                                duration: 0.05,
                                easing:   Easing::EaseIn,
                            };

                            if let Some(handle) = cx.start_animation(anim) {
                                self.pressed_anim.set(Some(handle));
                            } else {
                                self.pressed_t.set(0.0);
                                self.pressed_anim.set(None);
                            }
                        }

                        return true;
                    }

                    false
                }
                PointerEventKind::Up => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }

                    let (local_x, local_y) = pe.local_pos;
                    let inside = local_x >= 0.0 && local_x <= self.layout_bounds.width && local_y >= 0.0 && local_y <= self.layout_bounds.height;

                    if inside {
                        // The current Up path does not require prior Pressed state.
                        // The parent callback retains topology/permission authority.
                        if let Some(cb) = &mut self.on_toggle {
                            cb();
                        }

                        cx.invalidate_layout();
                    }

                    self.state = ToggleState::Idle;

                    // HAL021: Reset pressed visuals through the existing 70ms fade.
                    let anim = Animation {
                        from:     self.pressed_t.get(),
                        to:       0.0,
                        duration: 0.07,
                        easing:   Easing::EaseIn,
                    };

                    if let Some(handle) = cx.start_animation(anim) {
                        self.pressed_anim.set(Some(handle));
                    } else {
                        self.pressed_t.set(0.0);
                        self.pressed_anim.set(None);
                    }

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

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        // A locally pressed phase leaves hover state and its handle untouched.
        if self.state != ToggleState::Pressed {
            self.state = ToggleState::Hovered;

            // HAL021: Start the existing 120ms hover-in visual transition.
            let anim = Animation {
                from:     self.hover_t.get(),
                to:       1.0,
                duration: 0.12,
                easing:   Easing::EaseOut,
            };

            if let Some(handle) = cx.start_animation(anim) {
                self.hover_anim.set(Some(handle));
            } else {
                self.hover_t.set(1.0);
                self.hover_anim.set(None);
            }
        }
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        // Leaving hover does not replace an active local pressed phase.
        if self.state != ToggleState::Pressed {
            self.state = ToggleState::Idle;

            // HAL021: Start the existing 120ms hover-out visual transition.
            let anim = Animation {
                from:     self.hover_t.get(),
                to:       0.0,
                duration: 0.12,
                easing:   Easing::EaseIn,
            };

            if let Some(handle) = cx.start_animation(anim) {
                self.hover_anim.set(Some(handle));
            } else {
                self.hover_t.set(0.0);
                self.hover_anim.set(None);
            }
        }
    }

    // ANIM-INV-10: Mount resets only animation samples and handles; it leaves the
    // parent-projected expanded flag and local interaction phase untouched.
    fn on_mount(&mut self) {
        self.hover_t.set(0.0);
        self.hover_anim.set(None);
        self.pressed_t.set(0.0);
        self.pressed_anim.set(None);
    }

    fn debug_type_name(&self) -> &'static str {
        "DisclosureToggle"
    }
}

impl WidgetDowncast for DisclosureToggle {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
