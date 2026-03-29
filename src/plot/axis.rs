// RFC-HAL-296: Axis Configuration
//
// Axis type and display configuration for Plot dimensions.

/// Axis coordinate interpretation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisKind {
    /// Continuous time axis. Values are f64 microseconds since UNIX epoch.
    /// Labels format as datetime.
    Time,
    /// Linear numeric axis. Values are f64.
    /// Labels format as numbers.
    Linear,
    /// Logarithmic numeric axis. Values are f64 (stored linear,
    /// displayed logarithmic). Future extension.
    Log,
}

/// Axis configuration for one dimension of a Plot.
pub struct Axis {
    /// Coordinate interpretation and formatting.
    pub kind: AxisKind,
    /// Label formatting callback (value → display string).
    pub formatter: Option<Box<dyn Fn(f64) -> String>>,
    /// Whether axis labels are visible.
    pub show_labels: bool,
    /// Whether gridlines are drawn for this axis.
    pub show_grid: bool,
}

impl Axis {
    /// Create a new axis with the given kind. Labels and grid on by default.
    pub fn new(kind: AxisKind) -> Self {
        Self {
            kind,
            formatter: None,
            show_labels: true,
            show_grid: true,
        }
    }

    /// Convenience: create a time axis.
    pub fn time() -> Self {
        Self::new(AxisKind::Time)
    }

    /// Convenience: create a linear axis.
    pub fn linear() -> Self {
        Self::new(AxisKind::Linear)
    }

    /// Set a custom label formatter.
    pub fn with_formatter(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.formatter = Some(Box::new(f));
        self
    }

    /// Show or hide axis labels.
    pub fn with_labels(mut self, show: bool) -> Self {
        self.show_labels = show;
        self
    }

    /// Show or hide gridlines.
    pub fn with_grid(mut self, show: bool) -> Self {
        self.show_grid = show;
        self
    }
}
