//! RFC-HAL-265 §3–§6: Core icon type system.
//!
//! Pure data types for icon identity, classification, definition, and registry.
//! No renderer or widget dependencies.

use crate::core::scene::Color;
use crate::renderer::path::Path;

/// Stable identity token for icons. 4 bytes, cheap to pass everywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IconId(pub u32);

impl IconId {
    pub const CLOSE: IconId = IconId(1);
    pub const CHEVRON_RIGHT: IconId = IconId(2);
    pub const CHEVRON_DOWN: IconId = IconId(3);
    pub const PLUS: IconId = IconId(4);
    pub const MINUS: IconId = IconId(5);
    pub const CHECK: IconId = IconId(6);
    pub const SEARCH: IconId = IconId(7);
    pub const ARROW_UP: IconId = IconId(8);
    pub const ARROW_DOWN: IconId = IconId(9);
    pub const WARNING: IconId = IconId(10);
    pub const FOLDER: IconId = IconId(11);
    pub const FILE: IconId = IconId(12);
    pub const FOLDER_OPEN: IconId = IconId(13);
}

/// Semantic color role for a single layer within a multi-layer icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum LayerRole {
    /// Primary color, used as-is.
    Base = 0,
    /// Darkened — multiply RGB by 0.65.
    Shadow = 1,
    /// Lightened — lerp RGB toward 1.0 by 0.35.
    Highlight = 2,
    /// Strongly darkened — multiply RGB by 0.45. Thin edges/borders.
    Outline = 3,
}

impl LayerRole {
    /// Resolve this role against a base color, returning the concrete RGBA.
    /// Input and output are (r, g, b, a) with components in 0.0..=1.0.
    pub fn resolve(self, r: f32, g: f32, b: f32, a: f32) -> (f32, f32, f32, f32) {
        match self {
            LayerRole::Base => (r, g, b, a),
            LayerRole::Shadow => (r * 0.65, g * 0.65, b * 0.65, a),
            LayerRole::Highlight => (
                r + (1.0 - r) * 0.35,
                g + (1.0 - g) * 0.35,
                b + (1.0 - b) * 0.35,
                a,
            ),
            LayerRole::Outline => (r * 0.45, g * 0.45, b * 0.45, a),
        }
    }
}

/// A single path layer within a multi-layer icon definition.
#[derive(Debug, Clone)]
pub struct IconLayer {
    pub role: LayerRole,
    pub path: Path,
    pub fill_rule: FillRule,
}

/// SVG-compatible fill rule for path tessellation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillRule {
    NonZero,
    EvenOdd,
}

/// Semantic classification for icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconRole {
    Navigation,
    Action,
    Status,
    Structural,
    Entity,
    Indicator,
}

/// How the icon path should be rendered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconRenderMode {
    Fill,
    Stroke,
}

/// Logical pixel sizes per RFC-HAL-095 §11.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSize {
    XS,
    S,
    M,
    L,
    XL,
}

impl IconSize {
    pub fn logical_px(&self) -> f32 {
        match self {
            IconSize::XS => 10.0,
            IconSize::S => 12.0,
            IconSize::M => 14.0,
            IconSize::L => 16.0,
            IconSize::XL => 20.0,
        }
    }
}

/// Complete definition of an icon: path geometry, metadata, and classification.
pub struct IconDefinition {
    pub id: IconId,
    pub name: &'static str,
    pub layers: Vec<IconLayer>,
    pub viewbox_width: f32,
    pub viewbox_height: f32,
    pub default_mode: IconRenderMode,
    pub role: IconRole,
    pub path_hash: u64,
}

/// Widget-facing request type: "render icon X at this size/color/mode".
pub struct IconSpec {
    pub id: IconId,
    pub size: f32,
    pub color: Color,
    pub stroke_width: Option<f32>,
    pub mode: IconRenderMode,
}

/// Static lookup structure for icon definitions.
pub struct IconRegistry {
    definitions: &'static [IconDefinition],
}

impl IconRegistry {
    pub const fn new(definitions: &'static [IconDefinition]) -> Self {
        Self { definitions }
    }

    pub fn get(&self, id: IconId) -> Option<&IconDefinition> {
        self.definitions.iter().find(|d| d.id == id)
    }

    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }
}
