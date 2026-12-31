//! SPEC-HAL-265 §3–§6: Core icon type system.
//!
//! Pure data types for icon identity, classification, definition, and registry.
//! Geometry and fill rules use the ordinary renderer Path types.

pub use crate::renderer::path::FillRule;
use crate::{
    core::scene::Color,
    renderer::path::{Path, PathCommand},
};

/// Stable identity token for icons. 4 bytes, cheap to pass everywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IconId(
    /// Numeric identity carried by the caller. A registry lookup finds its definition, if present.
    pub u32,
);

impl IconId {
    /// ID for the close symbol.
    pub const CLOSE: IconId = IconId(1);

    /// ID for the right-pointing chevron.
    pub const CHEVRON_RIGHT: IconId = IconId(2);

    /// ID for the downward chevron.
    pub const CHEVRON_DOWN: IconId = IconId(3);

    /// ID for the plus sign.
    pub const PLUS: IconId = IconId(4);

    /// ID for the minus sign.
    pub const MINUS: IconId = IconId(5);

    /// ID for the checkmark.
    pub const CHECK: IconId = IconId(6);

    /// ID for the search symbol.
    pub const SEARCH: IconId = IconId(7);

    /// ID for the upward arrow.
    pub const ARROW_UP: IconId = IconId(8);

    /// ID for the downward arrow.
    pub const ARROW_DOWN: IconId = IconId(9);

    /// ID for the warning symbol.
    pub const WARNING: IconId = IconId(10);

    /// ID for the closed folder.
    pub const FOLDER: IconId = IconId(11);

    /// ID for the file symbol.
    pub const FILE: IconId = IconId(12);

    /// ID for the open folder.
    pub const FOLDER_OPEN: IconId = IconId(13);

    /// ID for the calendar symbol.
    pub const CALENDAR: IconId = IconId(14);

    /// ID for the select-all symbol.
    pub const SELECT_ALL: IconId = IconId(15);

    /// ID for the clear-all symbol.
    pub const CLEAR_ALL: IconId = IconId(16);

    /// ID for the settings symbol.
    pub const SETTINGS: IconId = IconId(17);

    /// ID for the globe symbol.
    pub const GLOBE: IconId = IconId(18);

    /// ID for the mail symbol.
    pub const MAIL: IconId = IconId(19);

    /// ID for the briefcase symbol.
    pub const BRIEFCASE: IconId = IconId(20);

    /// ID for the left-pointing chevron.
    pub const CHEVRON_LEFT: IconId = IconId(21);

    /// ID for the sun symbol.
    pub const SUN: IconId = IconId(22);

    /// ID for the moon symbol.
    pub const MOON: IconId = IconId(23);

    /// ID for the trash symbol.
    pub const TRASH: IconId = IconId(24);

    /// Filled structural disclosure pointing toward collapsed content.
    pub const DISCLOSURE_COLLAPSED: IconId = IconId(25);

    /// Filled structural disclosure pointing toward expanded content.
    pub const DISCLOSURE_EXPANDED: IconId = IconId(26);

    /// Square silhouette for an explicit critical priority badge.
    pub const PRIORITY_CRITICAL: IconId = IconId(27);

    /// Octagonal silhouette for an explicit warning priority badge.
    pub const PRIORITY_WARNING: IconId = IconId(28);

    /// Ring silhouette for an explicit advisory priority badge.
    pub const PRIORITY_ADVISORY: IconId = IconId(29);

    /// Returning arrow for refreshing content.
    pub const REFRESH: IconId = IconId(30);

    /// Funnel for filtering content.
    pub const FILTER: IconId = IconId(31);

    /// Paired solid pause bars.
    pub const PAUSE: IconId = IconId(32);

    /// Overlapping document outlines.
    pub const DUPLICATE: IconId = IconId(33);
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
    /// Applies the role's RGB arithmetic directly to the supplied components
    /// and returns `a` unchanged.
    pub fn resolve(self, r: f32, g: f32, b: f32, a: f32) -> (f32, f32, f32, f32) {
        match self {
            LayerRole::Base => (r, g, b, a),
            LayerRole::Shadow => (r * 0.65, g * 0.65, b * 0.65, a),
            LayerRole::Highlight => (r + (1.0 - r) * 0.35, g + (1.0 - g) * 0.35, b + (1.0 - b) * 0.35, a),
            LayerRole::Outline => (r * 0.45, g * 0.45, b * 0.45, a),
        }
    }
}

/// A single path layer within a multi-layer icon definition.
#[derive(Debug, Clone)]
pub struct IconLayer {
    /// Color role used for this layer.
    pub role: LayerRole,

    /// Authored geometry in the icon's viewbox coordinates.
    pub path: Path,

    /// Fill rule for the layer's path.
    pub fill_rule: FillRule,

    /// True for layers with computed geometry (line/circle expansion). Validator skips precision check.
    pub skip_precision: bool,
}

/// Semantic classification for icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconRole {
    /// Icon used for navigation between locations or views.
    Navigation,

    /// Icon representing an action or command.
    Action,

    /// Icon representing a state or outcome.
    Status,

    /// Icon marking a structural part of the interface.
    Structural,

    /// Icon representing an object or item.
    Entity,

    /// Icon serving as a visual indicator.
    Indicator,
}

/// How the icon path should be rendered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconRenderMode {
    /// Requests a filled path.
    Fill,

    /// Requests a stroked path.
    Stroke,
}

/// Named icon sizes in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSize {
    /// Extra-small size of 10 logical pixels.
    XS,

    /// Small size of 12 logical pixels.
    S,

    /// Medium size of 14 logical pixels.
    M,

    /// Large size of 16 logical pixels.
    L,

    /// Extra-large size of 20 logical pixels.
    XL,
}

impl IconSize {
    /// Returns the size in logical pixels.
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
    /// Numeric ID used to look up the definition.
    pub id: IconId,

    /// Static name assigned to the icon.
    pub name: &'static str,

    /// Path layers in their authored order.
    pub layers: Vec<IconLayer>,

    /// Width of the authored viewbox.
    pub viewbox_width: f32,

    /// Height of the authored viewbox.
    pub viewbox_height: f32,

    /// Default render mode stored with the definition.
    pub default_mode: IconRenderMode,

    /// Semantic classification of the icon.
    pub role: IconRole,

    /// Precomputed hash supplied for the path data.
    pub path_hash: u64,
}

/// A widget-facing request for an icon and its presentation values.
///
/// [`SceneBuilder::push_icon_spec`](crate::core::scene::SceneBuilder::push_icon_spec)
/// looks up `id` and forwards `size` and `color`. Registered built-in symbols
/// use their precomputed desktop outline at a standard icon size; custom
/// registries and raw definitions retain their authored geometry.
/// [`SceneBuilder::push_icon`](crate::core::scene::SceneBuilder::push_icon)
/// emits filled layer paths with their stored fill rules regardless of the
/// request's `mode` and `stroke_width` or the definition's `default_mode`.
pub struct IconSpec {
    /// ID to look up in the icon registry.
    pub id: IconId,

    /// Requested icon size in logical pixels.
    pub size: f32,

    /// Base color used to resolve the layer colors.
    pub color: Color,

    /// Optional width for a stroke request.
    pub stroke_width: Option<f32>,

    /// Explicit render mode requested by the caller.
    pub mode: IconRenderMode,
}

/// Static lookup structure for icon definitions.
pub struct IconRegistry {
    definitions:      &'static [IconDefinition],
    builtin_outlines: &'static [BuiltinIconOutlines],
}

// Existing named icon sizes and the stock 13px caption-sized icon slots.
pub(crate) const BUILTIN_ICON_SIZES: [f32; 6] = [10.0, 12.0, 13.0, 14.0, 16.0, 20.0];

pub(crate) struct BuiltinIconOutlines {
    pub original: &'static IconDefinition,
    pub sizes:    [IconDefinition; 6],
}

impl IconRegistry {
    /// Creates a registry backed by the supplied static slice in its existing order.
    pub const fn new(definitions: &'static [IconDefinition]) -> Self {
        Self {
            definitions,
            builtin_outlines: &[],
        }
    }

    pub(crate) fn with_builtin_outlines(definitions: &'static [IconDefinition], builtin_outlines: &'static [BuiltinIconOutlines]) -> Self {
        Self { definitions, builtin_outlines }
    }

    /// Resolve only outlines prepared for this exact borrowed built-in entry.
    /// Raw lookup, duplicate IDs and independent caller registries stay unchanged.
    pub(crate) fn presentation<'a>(&'a self, definition: &'a IconDefinition, size: f32) -> &'a IconDefinition {
        let Some(index) = BUILTIN_ICON_SIZES.iter().position(|&standard| standard == size) else {
            return definition;
        };

        self.builtin_outlines
            .iter()
            .find(|entry| std::ptr::eq(entry.original, definition))
            .map_or(definition, |entry| &entry.sizes[index])
    }

    pub(crate) fn get_for_size(&self, id: IconId, size: f32) -> Option<&IconDefinition> {
        self.get(id).map(|definition| self.presentation(definition, size))
    }

    /// Searches the slice in order and returns the first matching definition,
    /// or `None` if the ID is absent.
    pub fn get(&self, id: IconId) -> Option<&IconDefinition> {
        self.definitions.iter().find(|d| d.id == id)
    }

    /// Borrows all definitions in the order supplied to [`Self::new`].
    ///
    /// Each iterator starts independently with [`Self::len`] entries. An empty
    /// registry yields no entries. Repeated IDs keep their separate definitions,
    /// and [`Self::get`] still returns the first match. Iteration requires no
    /// allocation or geometry copy.
    ///
    /// ```
    /// use halcyon::core::icons::builtin_registry;
    ///
    /// let registry = builtin_registry();
    /// assert_eq!(registry.iter().count(), registry.len());
    /// ```
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &IconDefinition> + '_ {
        self.definitions.iter()
    }

    /// Returns the number of entries in the backing slice.
    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    /// Returns `true` when the backing slice is empty.
    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }
}

/// A finding produced by the checks in [`validate_icon`].
#[derive(Debug, Clone)]
pub enum IconViolation {
    /// A coordinate falls outside the tolerated viewbox bounds.
    ///
    /// Each axis uses a range from `-1.0` inclusive to its viewbox extent
    /// plus `1.0` exclusive.
    CoordinateOutOfBounds {
        /// Zero-based index of the layer containing the point.
        layer: usize,

        /// Recorded x coordinate of the checked point.
        x: f32,

        /// Recorded y coordinate of the checked point.
        y: f32,
    },

    /// Coordinate not integer or half-integer.
    CoordinatePrecision {
        /// Zero-based index of the layer containing the point.
        layer: usize,

        /// Recorded x coordinate of the checked point.
        x: f32,

        /// Recorded y coordinate of the checked point.
        y: f32,
    },

    /// More than 5 layers.
    TooManyLayers {
        /// Observed number of layers.
        count: usize,
    },

    /// Zero layers.
    NoLayers,

    /// A layer contains more than 24 non-`Close` path commands.
    TooManySegments {
        /// Zero-based index of the layer.
        layer: usize,

        /// Number of non-`Close` commands in the layer.
        count: usize,
    },

    /// The icon contains more than 72 non-`Close` path commands.
    TotalSegmentsExceeded {
        /// Total number of non-`Close` commands across all layers.
        count: usize,
    },

    /// At least one viewbox dimension differs from `24.0` by more than `1e-6`.
    ViewboxNotStandard {
        /// Supplied viewbox width.
        width: f32,

        /// Supplied viewbox height.
        height: f32,
    },
}

/// Checks layer counts, viewbox dimensions, path command counts, and coordinates.
///
/// Reports an empty layer list, more than five layers, or a viewbox dimension
/// whose difference from `24.0` exceeds `1e-6`. Commands other than `Close`,
/// including moves, count toward the limits of 24 per layer and 72 overall.
///
/// Checks endpoints and curve controls against the bounds described by
/// [`IconViolation::CoordinateOutOfBounds`]. The precision check requires
/// the absolute fractional part of each doubled coordinate to be below
/// `1e-6`. [`IconLayer::skip_precision`] skips only that precision check.
///
/// # Errors
///
/// Returns all accumulated violations, including a nonstandard viewbox.
pub fn validate_icon(def: &IconDefinition) -> Result<(), Vec<IconViolation>> {
    let mut violations = Vec::new();

    // SPEC-HAL-265A §10.1 (proposed) supplies the icon validation criteria.
    // Collect definition-wide findings before checking individual paths.
    if def.layers.is_empty() {
        violations.push(IconViolation::NoLayers);
    }

    if def.layers.len() > 5 {
        violations.push(IconViolation::TooManyLayers { count: def.layers.len() });
    }

    if (def.viewbox_width - 24.0).abs() > 1e-6 || (def.viewbox_height - 24.0).abs() > 1e-6 {
        violations.push(IconViolation::ViewboxNotStandard {
            width:  def.viewbox_width,
            height: def.viewbox_height,
        });
    }

    let vw = def.viewbox_width;
    let vh = def.viewbox_height;
    let mut total_segments = 0usize;

    // Count each non-close command and check the points it contributes.
    for (li, layer) in def.layers.iter().enumerate() {
        let check_precision = !layer.skip_precision;
        let mut seg_count = 0usize;
        for cmd in &layer.path.commands {
            match *cmd {
                PathCommand::MoveTo(x, y) | PathCommand::LineTo(x, y) => {
                    seg_count += 1;
                    check_coord(&mut violations, li, x, y, vw, vh, check_precision);
                }
                PathCommand::QuadTo(cx, cy, x, y) => {
                    seg_count += 1;
                    check_coord(&mut violations, li, cx, cy, vw, vh, check_precision);
                    check_coord(&mut violations, li, x, y, vw, vh, check_precision);
                }
                PathCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                    seg_count += 1;
                    check_coord(&mut violations, li, c1x, c1y, vw, vh, check_precision);
                    check_coord(&mut violations, li, c2x, c2y, vw, vh, check_precision);
                    check_coord(&mut violations, li, x, y, vw, vh, check_precision);
                }
                PathCommand::Close => {}
            }
        }

        if seg_count > 24 {
            violations.push(IconViolation::TooManySegments { layer: li, count: seg_count });
        }
        total_segments += seg_count;
    }

    if total_segments > 72 {
        violations.push(IconViolation::TotalSegmentsExceeded { count: total_segments });
    }

    if violations.is_empty() { Ok(()) } else { Err(violations) }
}

fn check_coord(violations: &mut Vec<IconViolation>, layer: usize, x: f32, y: f32, vw: f32, vh: f32, check_precision: bool) {
    // Use inclusive lower bounds and exclusive upper bounds for every point.
    if x < -1.0 || x >= vw + 1.0 || y < -1.0 || y >= vh + 1.0 {
        violations.push(IconViolation::CoordinateOutOfBounds { layer, x, y });
    }

    // Doubling the coordinates puts the half-unit grid on integer boundaries.
    if check_precision {
        let x_ok = (x * 2.0).fract().abs() < 1e-6;
        let y_ok = (y * 2.0).fract().abs() < 1e-6;
        if !x_ok || !y_ok {
            violations.push(IconViolation::CoordinatePrecision { layer, x, y });
        }
    }
}
