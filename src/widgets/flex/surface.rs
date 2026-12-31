//! Neutral stock materials on ordinary Flex, independent of layout and input.

use super::*;

/// A named desktop neutral material, resolved from the current Theme in Paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceRole {
    /// The workspace's base surface.
    Workspace,
    /// The outer application chrome.
    OuterChrome,
    /// A pane's ordinary heading band.
    PaneHeader,
    /// An ordinary working pane.
    WorkingSurface,
    /// A section band inside a pane.
    SectionBand,
    /// A recessed data well.
    DataWell,
}

/// The single inside edge that owns a subtle logical-pixel seam.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceEdge {
    Top,
    Right,
    Bottom,
    Left,
}

/// Immutable material authoring; it supplies no padding, size or interaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceTreatment {
    role: SurfaceRole,
    seam: Option<SurfaceEdge>,
}

impl SurfaceTreatment {
    /// Request a neutral stock fill without an implicit seam.
    pub fn new(role: SurfaceRole) -> Self {
        Self { role, seam: None }
    }

    /// Assign one explicit shared-contact owner.
    pub fn with_seam(mut self, edge: SurfaceEdge) -> Self {
        self.seam = Some(edge);
        self
    }

    /// The authored material role.
    pub fn role(self) -> SurfaceRole {
        self.role
    }

    /// The authored optional seam.
    pub fn seam(self) -> Option<SurfaceEdge> {
        self.seam
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FlexTreatment {
    Message(MessageBandStyle),
    Surface(SurfaceTreatment),
}

impl Flex {
    /// Request a neutral material. A literal background still controls its fill.
    /// The most recent surface or message-band request is the only treatment.
    pub fn with_surface(mut self, surface: SurfaceTreatment) -> Self {
        self.set_surface(Some(surface));
        self.band_paint_dirty = false;
        self
    }

    /// Replace or clear the neutral treatment. A changed assignment needs only
    /// local paint; an equal assignment is inert. Geometry is unchanged.
    pub fn set_surface(&mut self, surface: Option<SurfaceTreatment>) -> bool {
        let next = surface.map(FlexTreatment::Surface);
        if self.treatment == next {
            return false;
        }
        self.treatment = next;
        self.band_paint_dirty = true;
        true
    }

    /// The current neutral request, independent of literal fill precedence.
    pub fn surface(&self) -> Option<SurfaceTreatment> {
        match self.treatment {
            Some(FlexTreatment::Surface(surface)) => Some(surface),
            _ => None,
        }
    }

    pub(super) fn paint_surface(&self, cx: &mut PaintContext, rect: RectF, style: SurfaceTreatment) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let surfaces = &cx.theme.colors.surfaces;
        let fill = match style.role {
            SurfaceRole::Workspace => surfaces.base0,
            SurfaceRole::OuterChrome => surfaces.chrome,
            SurfaceRole::PaneHeader => surfaces.level3,
            SurfaceRole::WorkingSurface => surfaces.level1,
            SurfaceRole::SectionBand => surfaces.level2,
            SurfaceRole::DataWell => surfaces.content,
        };
        cx.scene.push_rect(rect, self.background.unwrap_or(fill), 1, cx.scene_key);
        if let Some(edge) = style.seam {
            let width = rect.width.min(1.0);
            let height = rect.height.min(1.0);
            let seam = match edge {
                SurfaceEdge::Top => RectF::new(rect.x, rect.y, rect.width, height),
                SurfaceEdge::Right => RectF::new(rect.right() - width, rect.y, width, rect.height),
                SurfaceEdge::Bottom => RectF::new(rect.x, rect.bottom() - height, rect.width, height),
                SurfaceEdge::Left => RectF::new(rect.x, rect.y, width, rect.height),
            };
            crate::widgets::divider::paint_divider(cx, seam, cx.theme.colors.borders.subtle);
        }
    }
}
