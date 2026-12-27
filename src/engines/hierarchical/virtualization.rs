// Numeric windowing over an already projected physical-index sequence.
// Topology determines descendant visibility; this module does not mutate topology
// or resolve columns. Fixed-height queries use direct arithmetic; variable-height
// queries reuse f64 prefix sums keyed by count, height version and topology stamp.

use crate::{engines::virtualization::VirtualizationStrategy, model::tabular::row_heights::RowHeights};

// Numeric-window caches over projected rows; no row identities are cached here.
#[derive(Debug)]
pub(crate) struct HierarchicalBlockVirtualization {
    // Variable heights accumulate in f64; metadata gates rebuilding the complete prefix vector.
    prefix_sums:         Vec<f64>,
    last_row_count:      usize,
    last_height_version: u64,
    last_topology_stamp: u64,

    // The fixed cache stores only numeric inputs/range, never row identity.
    last_fixed_window: Option<FixedWindow>,
}

#[derive(Debug)]
struct FixedWindow {
    viewport:  (f64, f64),
    height:    f32,
    row_count: usize,
    range:     (usize, usize, f64),
}

impl HierarchicalBlockVirtualization {
    pub(crate) fn new() -> Self {
        Self {
            prefix_sums:         Vec::new(),
            last_row_count:      0,
            last_height_version: 0,
            last_topology_stamp: 0,
            last_fixed_window:   None,
        }
    }

    // Compute the existing fixed-height floor/clamp range, including the bottom boundary row.
    fn compute_fixed_height(&self, viewport_top: f64, viewport_bottom: f64, h: f32, row_count: usize) -> (usize, usize, f64) {
        if h <= 0.0 {
            return (0, 0, 0.0);
        }

        // SPEC-PM-017 INV-PM-017-2: content-space products in f64.
        let h = h as f64;
        // SPEC-HAL-131B INV-VIRT-SCROLL-1 varies this range only with scroll at fixed viewport size, row height and count.
        // SPEC-HAL-131B INV-VIRT-SCROLL-2 and INV-VIRT-SCROLL-4 keep the range repeatable without reading realized rows or slots.
        // SPEC-HAL-131B INV-VIRT-SCROLL-3 keeps the first row monotone with scroll at fixed positive height and row count.
        let first = (viewport_top / h).floor().max(0.0) as usize;
        let first = first.min(row_count);
        let last = ((viewport_bottom / h).floor().max(0.0) as usize).saturating_add(1).min(row_count);
        let y_offset = first as f64 * h;
        (first, last, y_offset)
    }

    // Search previously built raw-height prefix sums with the existing partition-point bounds.
    fn compute_variable_height(&self, viewport_top: f64, viewport_bottom: f64, row_count: usize) -> (usize, usize, f64) {
        debug_assert_eq!(self.prefix_sums.len(), row_count + 1, "prefix_sums not built");

        let first = self.prefix_sums[1..].partition_point(|&p| p <= viewport_top);
        let first = first.min(row_count);
        let last = self.prefix_sums.partition_point(|&p| p <= viewport_bottom).min(row_count);
        let y_offset = self.prefix_sums[first];
        (first, last, y_offset)
    }

    // Rebuild all prefix sums only when count, height version or topology stamp differs.
    fn ensure_prefix_sums(&mut self, row_heights: &RowHeights, sorted_indices: &[usize], topology_stamp: u64) {
        let row_count = sorted_indices.len();
        let height_version = row_heights.height_version();

        if self.prefix_sums.len() == row_count + 1
            && self.last_row_count == row_count
            && self.last_height_version == height_version
            && self.last_topology_stamp == topology_stamp
        {
            return;
        }

        self.prefix_sums.clear();
        self.prefix_sums.reserve(row_count + 1);
        self.prefix_sums.push(0.0);
        // SPEC-PM-017 FORBID-PM-017-2: accumulate in f64.
        let mut cumulative: f64 = 0.0;
        for &row_index in sorted_indices {
            cumulative += row_heights.height_at(row_index) as f64;
            self.prefix_sums.push(cumulative);
        }

        self.last_row_count = row_count;
        self.last_height_version = height_version;
        self.last_topology_stamp = topology_stamp;
    }
}

impl VirtualizationStrategy for HierarchicalBlockVirtualization {
    fn compute_visible_range(
        &mut self,
        viewport_top: f64,
        viewport_bottom: f64,
        row_heights: &RowHeights,
        sorted_indices: &[usize],
        topology_stamp: u64,
    ) -> (usize, usize, f64) {
        let row_count = sorted_indices.len();
        if row_count == 0 || viewport_bottom <= viewport_top {
            return (0, 0, 0.0);
        }

        // SPEC-HAL-131B FORBID-VIRT-4 uses row metrics for the window without consulting realized widgets.
        if let Some(h) = row_heights.fixed_height() {
            let viewport = (viewport_top, viewport_bottom);
            // Scroll sync and a subsequent layout can ask about the same
            // window. Only the numeric range is cached here, never its rows.
            if let Some(window) = &self.last_fixed_window
                && window.viewport == viewport
                && window.height == h
                && window.row_count == row_count
            {
                return window.range;
            }

            let range = self.compute_fixed_height(viewport_top, viewport_bottom, h, row_count);

            self.last_fixed_window = Some(FixedWindow {
                viewport,
                height: h,
                row_count,
                range,
            });

            range
        } else {
            self.ensure_prefix_sums(row_heights, sorted_indices, topology_stamp);
            self.compute_variable_height(viewport_top, viewport_bottom, row_count)
        }
    }

    fn visible_range_from(&self, start: usize, end: usize) -> (usize, usize) {
        (start, end)
    }
}
