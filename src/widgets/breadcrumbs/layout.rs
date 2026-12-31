use super::{CrumbId, SEPARATOR, label_run};
use crate::core::{
    layout::Constraints,
    math::{RectF, Size},
    theme::{DensityMode, Theme},
    widget::LayoutContext,
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CrumbTarget {
    Entry(CrumbId),
    Overflow,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct CrumbCell {
    pub target:    CrumbTarget,
    pub source:    Option<usize>,
    pub enabled:   bool,
    pub current:   bool,
    pub rect:      RectF,
    pub separator: Option<RectF>,
    pub caption:   String,
    pub shortened: bool,
}

pub(super) struct PathLayout {
    pub cells:  Vec<CrumbCell>,
    pub hidden: Vec<usize>,
    pub size:   Size,
}

pub(super) fn inset(theme: &Theme) -> f32 {
    match theme.density {
        DensityMode::Compact => 4.0,
        DensityMode::Comfortable => 8.0,
        _ => 6.0,
    }
}

fn shortened(caption: &str, current: bool, width: f32, cx: &mut LayoutContext) -> String {
    let run = label_run(cx.theme, cx.text_engine, caption, current);
    if run.width <= width {
        return caption.to_owned();
    }
    if label_run(cx.theme, cx.text_engine, "…", current).width > width {
        return String::new();
    }

    // Both the authored grapheme and the shaped source cluster must stay whole.
    let mut clusters = run.clusters.iter().map(|cluster| &cluster.source).collect::<Vec<_>>();
    clusters.sort_unstable_by_key(|range| (range.start, range.end));
    let mut clusters = clusters.into_iter().peekable();
    let mut cluster_end = 0;
    let ends = caption
        .grapheme_indices(true)
        .map(|(index, grapheme)| index + grapheme.len())
        .filter(|end| {
            while let Some(range) = clusters.next_if(|range| range.start < *end) {
                cluster_end = cluster_end.max(range.end);
            }
            *end >= cluster_end
        })
        .collect::<Vec<_>>();
    let mut low = 0;
    let mut high = ends.len();
    while low < high {
        let middle = (low + high).div_ceil(2);
        let candidate = format!("{}…", &caption[..ends[middle - 1]]);
        if label_run(cx.theme, cx.text_engine, &candidate, current).width <= width {
            low = middle;
        } else {
            high = middle - 1;
        }
    }

    if low == 0 { "…".to_owned() } else { format!("{}…", &caption[..ends[low - 1]]) }
}

pub(super) fn resolve(crumbs: &[(CrumbId, String, bool)], current: Option<CrumbId>, cx: &mut LayoutContext, constraints: Constraints) -> PathLayout {
    if crumbs.is_empty() {
        return PathLayout {
            cells:  Vec::new(),
            hidden: Vec::new(),
            size:   Size::zero(),
        };
    }
    let padding = inset(cx.theme);
    let widths = crumbs
        .iter()
        .map(|(id, label, _)| label_run(cx.theme, cx.text_engine, label, Some(*id) == current).width + padding * 2.0)
        .collect::<Vec<_>>();
    let separator = cx.theme.ui_body(cx.theme.typography.font_size).shape(cx.text_engine, SEPARATOR);
    let gap = separator.width + 4.0;
    let overflow_width = label_run(cx.theme, cx.text_engine, "…", false).width + padding * 2.0;
    let natural = widths.iter().sum::<f32>() + gap * crumbs.len().saturating_sub(1) as f32;
    let size = constraints.constrain(Size::new(natural, cx.theme.geometry.button.height));
    if size.width <= 0.0 || size.height < separator.height {
        return PathLayout {
            cells: Vec::new(),
            hidden: Vec::new(),
            size,
        };
    }

    let current_index = crumbs.iter().position(|(id, _, _)| Some(*id) == current).unwrap_or(crumbs.len() - 1);
    let path_for = |kept: &[usize]| {
        let mut path = Vec::new();
        let mut kept = kept.iter().copied().peekable();
        let mut omitted = false;
        for index in 0..crumbs.len() {
            if kept.next_if_eq(&index).is_some() {
                path.push(Some(index));
            } else if !omitted {
                path.push(None);
                omitted = true;
            }
        }
        path
    };
    let path_width = |path: &[Option<usize>]| {
        path.iter().map(|index| index.map_or(overflow_width, |index| widths[index])).sum::<f32>() + gap * path.len().saturating_sub(1) as f32
    };
    let mut selected = (0..crumbs.len()).map(Some).collect::<Vec<_>>();
    if natural > size.width {
        let mut keep = vec![0, current_index.saturating_sub(1), current_index];
        keep.sort_unstable();
        keep.dedup();
        selected = path_for(&keep);
        if path_width(&selected) > size.width {
            keep = vec![0, current_index];
            keep.dedup();
            selected = path_for(&keep);
        }
        if path_width(&selected) > size.width {
            selected = path_for(&[current_index]);
        }
    }
    let omitted = selected.iter().flatten().count() < crumbs.len();
    if omitted && path_width(&selected) > size.width && size.width < overflow_width * 2.0 + gap {
        selected = if size.width >= overflow_width { vec![None] } else { vec![] };
    }

    let selected_count = selected.len();
    let fixed = selected.iter().filter(|index| index.is_none()).count() as f32 * overflow_width + gap * selected_count.saturating_sub(1) as f32;
    let remaining = (size.width - fixed).max(0.0);
    let text_total = selected.iter().flatten().map(|index| widths[*index]).sum::<f32>();
    let mut cells = Vec::with_capacity(selected_count);
    let mut cursor = 0.0;
    for (position, index) in selected.into_iter().enumerate() {
        let separator = (position > 0).then(|| {
            let rect = RectF::new(cursor, 0.0, gap, size.height);
            cursor += gap;
            rect
        });
        let (target, caption, current, width) = match index {
            Some(index) => {
                let width = if text_total > remaining { widths[index] * remaining / text_total } else { widths[index] };
                (CrumbTarget::Entry(crumbs[index].0), crumbs[index].1.as_str(), Some(crumbs[index].0) == current, width)
            }
            None => (CrumbTarget::Overflow, "…", false, overflow_width),
        };
        // An intrinsic slot already includes the measured run. Subtracting its
        // padding again can lose an f32 step and falsely shorten that exact fit.
        let caption_fit = if index.is_none() || index.is_some_and(|index| width >= widths[index]) {
            caption.to_owned()
        } else {
            shortened(caption, current, (width - padding * 2.0).max(0.0), cx)
        };
        if caption_fit.is_empty() {
            continue;
        }
        cells.push(CrumbCell {
            target,
            source: index,
            enabled: index.is_none_or(|index| crumbs[index].2),
            current,
            rect: RectF::new(cursor, 0.0, width, size.height),
            separator,
            shortened: caption_fit != caption || index.is_none(),
            caption: caption_fit,
        });
        cursor += width;
    }

    let mut visible = cells.iter().filter_map(|cell| cell.source).peekable();
    let hidden = (0..crumbs.len())
        .filter(|index| visible.next_if_eq(index).is_none() && Some(crumbs[*index].0) != current)
        .collect();

    PathLayout { cells, hidden, size }
}
