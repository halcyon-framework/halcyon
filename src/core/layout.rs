use crate::utils::math::Size;

/// Layout constraints passed down the widget tree
/// Defines min/max bounds for width and height
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Constraints {
    pub min_width: f32,
    pub max_width: f32,
    pub min_height: f32,
    pub max_height: f32,
}

impl Constraints {
    pub fn new(min_width: f32, max_width: f32, min_height: f32, max_height: f32) -> Self {
        Self {
            min_width,
            max_width,
            min_height,
            max_height,
        }
    }

    /// Tight constraints - forces exact size
    pub fn tight(size: Size) -> Self {
        Self {
            min_width: size.width,
            max_width: size.width,
            min_height: size.height,
            max_height: size.height,
        }
    }

    /// Loose constraints - allows any size up to max
    pub fn loose(max_size: Size) -> Self {
        Self {
            min_width: 0.0,
            max_width: max_size.width,
            min_height: 0.0,
            max_height: max_size.height,
        }
    }

    /// Unbounded constraints
    pub fn unbounded() -> Self {
        Self {
            min_width: 0.0,
            max_width: f32::INFINITY,
            min_height: 0.0,
            max_height: f32::INFINITY,
        }
    }

    /// Constrain a size to fit within these constraints
    pub fn constrain(&self, size: Size) -> Size {
        Size {
            width: size.width.clamp(self.min_width, self.max_width),
            height: size.height.clamp(self.min_height, self.max_height),
        }
    }

    /// Check if size satisfies constraints
    pub fn satisfies(&self, size: Size) -> bool {
        size.width >= self.min_width
            && size.width <= self.max_width
            && size.height >= self.min_height
            && size.height <= self.max_height
    }

    /// Tighten constraints with additional bounds
    pub fn tighten(
        &self,
        min_width: Option<f32>,
        max_width: Option<f32>,
        min_height: Option<f32>,
        max_height: Option<f32>,
    ) -> Self {
        Self {
            min_width: min_width.unwrap_or(self.min_width).max(self.min_width),
            max_width: max_width.unwrap_or(self.max_width).min(self.max_width),
            min_height: min_height.unwrap_or(self.min_height).max(self.min_height),
            max_height: max_height.unwrap_or(self.max_height).min(self.max_height),
        }
    }

    /// Loosen width constraints
    pub fn loosen_width(&self) -> Self {
        Self {
            min_width: 0.0,
            max_width: self.max_width,
            min_height: self.min_height,
            max_height: self.max_height,
        }
    }

    /// Loosen height constraints
    pub fn loosen_height(&self) -> Self {
        Self {
            min_width: self.min_width,
            max_width: self.max_width,
            min_height: 0.0,
            max_height: self.max_height,
        }
    }
}

/// Flexbox-style alignment
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    Start,
    Center,
    End,
    Stretch,
}

/// Flexbox-style justification (main axis distribution)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Justification {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

/// Flex properties for a widget
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlexParams {
    pub grow: f32,
    pub shrink: f32,
    pub basis: f32,
}

impl FlexParams {
    pub fn new(grow: f32, shrink: f32, basis: f32) -> Self {
        Self {
            grow,
            shrink,
            basis,
        }
    }

    pub fn fixed(size: f32) -> Self {
        Self {
            grow: 0.0,
            shrink: 0.0,
            basis: size,
        }
    }

    pub fn flexible(grow: f32) -> Self {
        Self {
            grow,
            shrink: 1.0,
            basis: 0.0,
        }
    }
}

impl Default for FlexParams {
    fn default() -> Self {
        Self {
            grow: 0.0,
            shrink: 1.0,
            basis: 0.0,
        }
    }
}

/// Axis for flex layout
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Spacing/padding values
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeInsets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl EdgeInsets {
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub const fn all(value: f32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    pub const fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    pub const fn zero() -> Self {
        Self {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        }
    }

    pub const fn horizontal(&self) -> f32 {
        self.left + self.right
    }

    pub const fn vertical(&self) -> f32 {
        self.top + self.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constraints_constrain() {
        let c = Constraints::new(50.0, 200.0, 50.0, 200.0);
        assert_eq!(
            c.constrain(Size::new(100.0, 100.0)),
            Size::new(100.0, 100.0)
        );
        assert_eq!(c.constrain(Size::new(10.0, 10.0)), Size::new(50.0, 50.0));
        assert_eq!(
            c.constrain(Size::new(300.0, 300.0)),
            Size::new(200.0, 200.0)
        );
    }
}
