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
    pub path: Path,
    pub viewbox_width: f32,
    pub viewbox_height: f32,
    pub fill_rule: FillRule,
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
