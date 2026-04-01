// RFC-HAL-299: Price Levels — horizontal markers with tags.

/// Line rendering style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceLevelLine {
    Solid,
    Dashed,
    Dotted,
}

impl Default for PriceLevelLine {
    fn default() -> Self {
        Self::Solid
    }
}

/// Tag anchor position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagSide {
    Right,
    Left,
}

impl Default for TagSide {
    fn default() -> Self {
        Self::Right
    }
}

/// A single line of text inside a tag.
#[derive(Debug, Clone)]
pub struct TagLine {
    pub text: String,
    pub color: Option<[f32; 4]>,
    pub dimmed: bool,
}

impl TagLine {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            color: None,
            dimmed: false,
        }
    }

    pub fn color(mut self, color: [f32; 4]) -> Self {
        self.color = Some(color);
        self
    }

    pub fn dimmed(mut self) -> Self {
        self.dimmed = true;
        self
    }
}

/// A horizontal price line with an attached tag.
#[derive(Debug, Clone)]
pub struct PriceLevel {
    pub id: u64,
    pub y: f64,
    pub color: [f32; 4],
    pub line_style: PriceLevelLine,
    pub tag_side: TagSide,
    pub tag: Vec<TagLine>,
    pub draggable: bool,
    pub group: Option<String>,
}

impl Default for PriceLevel {
    fn default() -> Self {
        Self {
            id: 0,
            y: 0.0,
            color: [0.5, 0.5, 0.5, 0.8],
            line_style: PriceLevelLine::Solid,
            tag_side: TagSide::Right,
            tag: Vec::new(),
            draggable: false,
            group: None,
        }
    }
}

/// Events emitted by price level interaction.
#[derive(Debug, Clone)]
pub enum PriceLevelEvent {
    Moved { id: u64, old_y: f64, new_y: f64 },
    Clicked { id: u64 },
    HoverEnter { id: u64 },
    HoverLeave { id: u64 },
}

/// Where the tag sits relative to its anchor point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagAnchor {
    Above,
    Below,
    Right,
    Left,
}

impl Default for TagAnchor {
    fn default() -> Self {
        Self::Above
    }
}

/// Freestanding label at world coordinates.
#[derive(Debug, Clone)]
pub struct PlotTag {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub tag: Vec<TagLine>,
    pub color: [f32; 4],
    pub anchor: TagAnchor,
}

impl Default for PlotTag {
    fn default() -> Self {
        Self {
            id: 0,
            x: 0.0,
            y: 0.0,
            tag: Vec::new(),
            color: [0.5, 0.5, 0.5, 0.8],
            anchor: TagAnchor::Above,
        }
    }
}
