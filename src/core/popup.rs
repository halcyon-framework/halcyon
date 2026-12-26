//! Shared popup placement utilities.
//! Used by DatePickerField, ColorPickerField, ComboBox,
//! ContextMenu, Tooltip, and any future popup widget.

use crate::core::math::RectF;

/// Width negotiation shared by popup-hosting widgets. It is independent of
/// application keyboard authority and of the popup's visual appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PopupWidthPolicy {
    /// Keep the owner's preferred content width, at least as wide as the trigger.
    #[default]
    Content,

    /// Use the exact allocated trigger width, including its existing text clip.
    MatchTrigger,
}

/// Construction-time popup interaction/geometry rules. The widget still owns
/// its anchor, viewport placement, input routing and resolver transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PopupInteractionPolicy {
    /// Width rule used for the supplied trigger and preferred content widths.
    /// Defaults to [`PopupWidthPolicy::Content`].
    pub width: PopupWidthPolicy,
}

impl PopupInteractionPolicy {
    /// Select a popup width from the supplied values.
    ///
    /// [`PopupWidthPolicy::Content`] returns
    /// `trigger_width.max(preferred_content_width)`.
    /// [`PopupWidthPolicy::MatchTrigger`] returns `trigger_width` exactly.
    pub fn resolve_width(self, trigger_width: f32, preferred_content_width: f32) -> f32 {
        match self.width {
            PopupWidthPolicy::Content => trigger_width.max(preferred_content_width),
            PopupWidthPolicy::MatchTrigger => trigger_width,
        }
    }
}

/// Place a popup relative to an anchor in a viewport with origin `(0, 0)`.
///
/// Supply the anchor and both sizes in the same coordinate space. Choose
/// below the anchor if the popup's bottom is at most `viewport_h`. Otherwise,
/// choose above if the popup's top is at least zero. If neither check passes,
/// choose below when its available gap is at least the gap above, and above
/// otherwise.
///
/// Start at `anchor.x`. If the right edge exceeds `viewport_w`, set x to
/// `(viewport_w - popup_w).max(0.0)`. Then clamp a negative x to zero.
///
/// Returns `(rect, opened_above)`. The rectangle uses the supplied dimensions
/// and the y position of the chosen side, so it can extend beyond the viewport.
/// `opened_above` is true exactly when the above branch was chosen.
pub fn compute_popup_rect(anchor: RectF, popup_w: f32, popup_h: f32, viewport_w: f32, viewport_h: f32) -> (RectF, bool) {
    // Test the anchor-aligned vertical positions before comparing the gaps.
    let below_y = anchor.y + anchor.height;
    let above_y = anchor.y - popup_h;
    let fits_below = below_y + popup_h <= viewport_h;
    let fits_above = above_y >= 0.0;

    let (y, opened_above) = if fits_below {
        (below_y, false)
    } else if fits_above {
        (above_y, true)
    } else {
        // Neither fits — pick whichever has more space
        if (viewport_h - below_y) >= anchor.y { (below_y, false) } else { (above_y, true) }
    };

    let mut x = anchor.x;

    // Right overflow uses a right-aligned position with a zero floor.
    if x + popup_w > viewport_w {
        x = (viewport_w - popup_w).max(0.0);
    }

    // Clamp a negative x even when the right edge fits.
    if x < 0.0 {
        x = 0.0;
    }

    (RectF::new(x, y, popup_w, popup_h), opened_above)
}
