use crate::utils::math::{Point, RectF};
use std::time::Instant;

// ============================================================================
// RFC-HAL-044: SceneFrame - UI Thread to Platform Thread Transfer
// ============================================================================

/// RFC-HAL-044: A complete frame produced by the UI thread, ready for rendering.
///
/// This struct is sent from the UI thread to the platform thread via a channel.
/// It contains only CPU-side data - no GPU handles or wgpu types.
#[derive(Debug)]
pub struct SceneFrame {
    /// When this frame was built (for latency tracking)
    pub build_time: Instant,
    /// Monotonic frame counter (for ordering and debugging)
    pub frame_id: u64,
    /// The scene graph to render
    pub scene: SceneGraph,
}

impl SceneFrame {
    /// Create a new scene frame
    pub fn new(build_time: Instant, frame_id: u64, scene: SceneGraph) -> Self {
        Self {
            build_time,
            frame_id,
            scene,
        }
    }
}

/// Color in RGBA format (0.0-1.0 range)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn from_hex(hex: u32) -> Self {
        let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
        let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
        let b = (hex & 0xFF) as f32 / 255.0;
        Self { r, g, b, a: 1.0 }
    }

    pub const WHITE: Color = Color::rgb(1.0, 1.0, 1.0);
    pub const BLACK: Color = Color::rgb(0.0, 0.0, 0.0);
    pub const TRANSPARENT: Color = Color::rgba(0.0, 0.0, 0.0, 0.0);
}

/// Z-order for scene nodes (higher = rendered later = on top)
pub type ZIndex = u32;

/// Scene node ID for scene graph
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SceneNodeId(pub usize);

/// Scene graph node types
#[derive(Debug, Clone)]
pub enum SceneNode {
    /// Solid filled rectangle
    Rect(RectNode),
    /// Rectangle with border
    BorderRect(BorderRectNode),
    /// Rectangle with rounded corners
    RoundedRect(RoundedRectNode),
    /// Text run with positioned glyphs
    Text(TextNode),
    /// Textured image quad
    Image(ImageNode),
    /// Clip region for children
    Clip(ClipNode),
    /// Offscreen layer for compositing
    Layer(LayerNode),
}

/// Solid filled rectangle
#[derive(Debug, Clone)]
pub struct RectNode {
    pub rect: RectF,
    pub color: Color,
    pub z_index: ZIndex,
}

/// Rectangle with border stroke
#[derive(Debug, Clone)]
pub struct BorderRectNode {
    pub rect: RectF,
    pub fill_color: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub z_index: ZIndex,
}

/// Rectangle with rounded corners
#[derive(Debug, Clone)]
pub struct RoundedRectNode {
    pub rect: RectF,
    pub color: Color,
    pub radius: f32,
    pub z_index: ZIndex,
}

/// Text run with layouted glyphs
#[derive(Debug, Clone)]
pub struct TextNode {
    pub position: Point,
    pub text: String,
    pub font_size: f32,
    pub color: Color,
    pub z_index: ZIndex,
}

/// Textured image quad
#[derive(Debug, Clone)]
pub struct ImageNode {
    pub rect: RectF,
    pub texture_id: u64,
    pub z_index: ZIndex,
}

/// Clip region - children are clipped to this rect
#[derive(Debug, Clone)]
pub struct ClipNode {
    pub rect: RectF,
    pub children: Vec<SceneNode>,
    pub z_index: ZIndex,
}

/// Offscreen layer for effects (shadows, blur, etc.)
#[derive(Debug, Clone)]
pub struct LayerNode {
    pub rect: RectF,
    pub children: Vec<SceneNode>,
    pub opacity: f32,
    pub z_index: ZIndex,
}

/// Scene graph - tree of drawable primitives
#[derive(Debug)]
pub struct SceneGraph {
    pub root: Vec<SceneNode>,
}

impl SceneGraph {
    pub fn new() -> Self {
        Self { root: Vec::new() }
    }

    pub fn clear(&mut self) {
        self.root.clear();
    }
}

impl Default for SceneGraph {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for constructing scene graphs
pub struct SceneBuilder {
    nodes: Vec<SceneNode>,
    clip_stack: Vec<(RectF, usize)>, // (clip_rect, start_index)
}

impl SceneBuilder {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            clip_stack: Vec::new(),
        }
    }

    /// Begin a clipping region (stack-based)
    pub fn begin_clip(&mut self, rect: RectF) {
        let start_index = self.nodes.len();
        self.clip_stack.push((rect, start_index));
    }

    /// End the current clipping region
    pub fn end_clip(&mut self) {
        if let Some((clip_rect, start_index)) = self.clip_stack.pop() {
            let clipped_nodes = self.nodes.drain(start_index..).collect();
            self.nodes.push(SceneNode::Clip(ClipNode {
                rect: clip_rect,
                children: clipped_nodes,
                z_index: 1,
            }));
        }
    }

    pub fn push_rect(&mut self, rect: RectF, color: Color, z_index: ZIndex) {
        self.nodes.push(SceneNode::Rect(RectNode {
            rect,
            color,
            z_index,
        }));
    }

    pub fn push_border_rect(
        &mut self,
        rect: RectF,
        fill_color: Color,
        border_color: Color,
        border_width: f32,
        z_index: ZIndex,
    ) {
        self.nodes.push(SceneNode::BorderRect(BorderRectNode {
            rect,
            fill_color,
            border_color,
            border_width,
            z_index,
        }));
    }

    pub fn push_rounded_rect(&mut self, rect: RectF, color: Color, radius: f32, z_index: ZIndex) {
        self.nodes.push(SceneNode::RoundedRect(RoundedRectNode {
            rect,
            color,
            radius,
            z_index,
        }));
    }

    pub fn push_text(
        &mut self,
        position: Point,
        text: String,
        font_size: f32,
        color: Color,
        z_index: ZIndex,
    ) {
        self.nodes.push(SceneNode::Text(TextNode {
            position,
            text,
            font_size,
            color,
            z_index,
        }));
    }

    pub fn push_image(&mut self, rect: RectF, texture_id: u64, z_index: ZIndex) {
        self.nodes.push(SceneNode::Image(ImageNode {
            rect,
            texture_id,
            z_index,
        }));
    }

    pub fn push_clip(&mut self, rect: RectF, children: Vec<SceneNode>, z_index: ZIndex) {
        self.nodes.push(SceneNode::Clip(ClipNode {
            rect,
            children,
            z_index,
        }));
    }

    pub fn push_layer(
        &mut self,
        rect: RectF,
        children: Vec<SceneNode>,
        opacity: f32,
        z_index: ZIndex,
    ) {
        self.nodes.push(SceneNode::Layer(LayerNode {
            rect,
            children,
            opacity,
            z_index,
        }));
    }

    pub fn build(self) -> SceneGraph {
        SceneGraph { root: self.nodes }
    }
}

impl Default for SceneBuilder {
    fn default() -> Self {
        Self::new()
    }
}
