//! Layout-derived faces and tracks shared by control input and paint; no routing authority.

use crate::{controls::Role, model::Family, recipes};
use halcyon::core::{math::RectF, widget::FocusIndicatorGeometry};

/// Logical clearance between the visible face and its focus border.
pub(super) const FOCUS_GAP: f32 = 2.0;

/// One painted rounded rectangle; square boxes and circles are limiting cases.
#[derive(Clone, Copy, Debug)]
pub(super) struct Face {
    /// Actual current painted face in scene coordinates.
    pub rect: RectF,

    /// Effective radius clamped to that face.
    pub radius: f32,
}

impl Face {
    pub fn new(rect: RectF, radius: f32) -> Self {
        Self {
            rect,
            radius: radius.max(0.0).min(rect.width.min(rect.height).max(0.0) * 0.5),
        }
    }

    /// The parallel outer contour keeps one clearance at straight and curved edges.
    pub fn focus_geometry(self) -> FocusIndicatorGeometry {
        FocusIndicatorGeometry {
            rect:   RectF::new(self.rect.x - FOCUS_GAP, self.rect.y - FOCUS_GAP, self.rect.width + 2.0 * FOCUS_GAP, self.rect.height + 2.0 * FOCUS_GAP),
            radius: self.radius + FOCUS_GAP,
        }
    }
}

/// Geometry only; routing and capture remain with the framework.
#[derive(Clone, Copy, Debug)]
pub(super) enum ScalarGeometry {
    Rail { track: RectF, thumb: Face },
    Rotary { knob: Face },
}

impl ScalarGeometry {
    pub fn focus_face(self) -> Face {
        match self {
            Self::Rail { thumb, .. } => thumb,
            Self::Rotary { knob } => knob,
        }
    }
}

fn inset(rect: RectF, amount: f32) -> RectF {
    RectF::new(rect.x + amount, rect.y + amount, (rect.width - amount * 2.0).max(0.0), (rect.height - amount * 2.0).max(0.0))
}

/// Both paint and focus consume this exact discrete face.
pub(super) fn discrete(family: Family, role: Role, rect: RectF, enabled: bool, pressed: bool) -> Face {
    match family {
        Family::Classic => Face::new(inset(rect, 1.0), 0.0),
        Family::Soft => Face::new(inset(rect, 3.0), rect.height * 0.5),
        Family::Web if role == Role::Action && enabled && pressed => {
            Face::new(RectF::new(rect.x + 1.0, rect.y + 3.0, (rect.width - 2.0).max(0.0), (rect.height - 4.0).max(0.0)), 6.0)
        }
        Family::Web => Face::new(inset(rect, 1.0), 6.0),
        Family::Instrument => Face::new(inset(rect, 1.0), 3.0),
        _ => recipes::discrete_face(family, role, rect, enabled && pressed),
    }
}

/// Absolute input and painting share this layout-derived rail allocation.
pub(super) fn rail_track(family: Family, rect: RectF) -> RectF {
    let (padding, height) = if family.historical() {
        (22.0, if matches!(family, Family::WindowsXp | Family::Windows8 | Family::Libadwaita) { 10.0 } else { 6.0 })
    } else if family == Family::Soft {
        (20.0, 18.0)
    } else {
        (14.0, 8.0)
    };

    RectF::new(rect.x + padding, rect.y + if family.historical() { 64.0 } else { 61.0 }, (rect.width - 2.0 * padding).max(0.0), height)
}

/// The scalar focus target is its real thumb or knob.
pub(super) fn scalar(family: Family, rect: RectF, value: f32) -> ScalarGeometry {
    if family.historical() {
        return recipes::scalar_geometry(family, rect, value);
    }

    if family == Family::Instrument {
        return ScalarGeometry::Rotary {
            knob: Face::new(RectF::new(rect.x + 27.0, rect.y + 42.0, 76.0, 76.0), 38.0),
        };
    }

    let track = rail_track(family, rect);
    let x = track.x + track.width * value / 100.0;
    let thumb = match family {
        Family::Soft => Face::new(RectF::new(x - 16.0, track.y - 7.0, 32.0, 32.0), 16.0),
        Family::Web => Face::new(RectF::new(x - 5.0, track.y - 14.0, 10.0, 10.0), 5.0),
        _ => Face::new(RectF::new(x - 7.0, track.y - 12.0, 15.0, 29.0), 0.0),
    };

    ScalarGeometry::Rail { track, thumb }
}
