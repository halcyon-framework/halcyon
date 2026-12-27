//! Canonical scroll offsets, anchor resolution and per-axis gesture metadata.
//!
//! SPEC-HAL-131A owns the scroll substrate; SPEC-HAL-133 owns linked coordination.
//! [`ScrollState`] holds content-reported extents, a layout-supplied viewport and
//! either an anchor intent or an absolute offset. Its public fields are raw
//! carriers: hard bounds are restored by explicit settling operations, not by
//! every assignment or extent change.
//!
//! Effectful engine anchor placement belongs to the post-layout/pre-paint owner
//! under HAL131A's later locked stages 13/14 and HAL352. The ScrollArea pipeline
//! dirty-gates its own jump/clear path. [`ScrollState::resolve_anchor`] is a
//! separate helper: it neither checks nor clears the dirty flag and acquires no
//! phase or scheduling authority. Raw math, metadata and read-only queries do not
//! themselves establish a pipeline phase.
//!
//! HAL142/142A keep visual projection and interaction authority separate. These
//! geometry values supply neither visual-state inference nor capture, routing or
//! input qualification. Linked receivers clamp against their own surface bounds;
//! propagation, ordering and token-loop prevention remain with engine coordination.
//! No operation here realizes content, runs a timer or requests a frame.

use crate::core::math::{Point, Size};

/// Caller-supplied group identity for SPEC-HAL-133 linked scrolling.
///
/// Sharing an ID identifies a coordination group; it does not share ScrollState,
/// register a surface or enforce synchronization. Each surface stores its own group
/// attachment; engine coordination propagates intents, and followers keep local bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScrollGroupId(
    /// Raw group key; construction does not allocate or verify uniqueness.
    pub u64,
);

impl ScrollGroupId {
    /// Wraps the supplied group key without registration or validation.
    pub const fn new(id: u64) -> Self {
        Self(id)
    }
}

/// Content-defined identity used to locate an anchor target.
///
/// SPEC-HAL-131A B.2 leaves mapping to an [`AnchorResolver`]. This value does not
/// look up content, prove that a target exists or impose a global ID namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AnchorId(
    /// Raw target key whose meaning and stability belong to the content owner.
    pub u64,
);

impl AnchorId {
    /// Wraps the content owner's target key without resolving or validating it.
    pub const fn new(id: u64) -> Self {
        Self(id)
    }
}

/// Anchor intent relating a content target to a desired viewport coordinate.
///
/// SPEC-HAL-131A B.2 preserves identity across content changes that retain the
/// target. The resolver maps this intent to a content-space point; mutating
/// resolution subtracts `viewport_offset` and clamps against current bounds.
/// This copied value neither resolves itself nor establishes target freshness.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollAnchor {
    /// Content-defined target identity supplied to the resolver.
    pub target_id: AnchorId,

    /// Offset within that target, interpreted by the content's resolver.
    pub target_offset: Point,

    /// Desired viewport coordinate subtracted from the resolved content point.
    pub viewport_offset: Point,
}

impl ScrollAnchor {
    /// Stores the three supplied anchor components without lookup or validation.
    pub const fn new(target_id: AnchorId, target_offset: Point, viewport_offset: Point) -> Self {
        Self {
            target_id,
            target_offset,
            viewport_offset,
        }
    }
}

/// Content-owned mapping from anchor identities and offsets to content geometry.
///
/// The engine's effectful placement follows the post-layout/pre-paint owner in
/// SPEC-HAL-131A/352. This public trait neither restricts who can hold a resolver
/// reference nor enforces a phase, scheduling rule or exclusive caller.
///
/// State queries and explicit jumps have different failure policies; each
/// [`ScrollState`] method documents whether it preserves, replaces or clears an
/// anchor. A resolver implementation supplies the actual lookup behavior.
pub trait AnchorResolver {
    /// Resolves the supplied anchor to a content-space point, or returns `None`.
    ///
    /// The caller's placement operation subtracts the anchor's viewport offset.
    /// This method does not itself assign ScrollState or select a fallback.
    fn resolve_anchor(&self, anchor: &ScrollAnchor) -> Option<Point>;

    /// Proposes a nearest valid anchor when the original target cannot resolve.
    ///
    /// Return `None` when no fallback is available. The caller must still resolve
    /// a returned anchor; returning one does not itself move the viewport.
    fn find_nearest_anchor(&self, anchor: &ScrollAnchor) -> Option<ScrollAnchor>;
}

/// Canonical offset, anchor intent and extents for one scroll surface.
///
/// SPEC-HAL-131A's host owns scroll position and viewport geometry. Content
/// reports its extent; engine coordination does not merge this state with a
/// follower's state. Public fields and copied values do not enforce those owners.
///
/// Explicit absolute operations clear the anchor and clamp the affected axes.
/// Extent setters do not clamp, and several anchor operations deliberately retain
/// the dirty flag. The engine's post-layout hook owns dirty-gated settlement;
/// calling a raw state helper does not schedule that hook or prove presentation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollState {
    /// Stored content-space offset; explicit settling methods restore hard bounds.
    ///
    /// INV-STATE-2 governs settled state. Raw field writes and extent setters do
    /// not themselves keep this value inside [`max_scroll`](Self::max_scroll).
    pub logical_offset: Point,

    /// Optional anchor intent, authoritative until an explicit absolute operation.
    ///
    /// INV-STATE-1 distinguishes anchor intent from absolute offset authority.
    /// Assigning this raw field does not dirty, resolve or validate the anchor.
    pub anchor: Option<ScrollAnchor>,

    /// Resolution demand tracked separately from the optional anchor.
    ///
    /// Some operations clear only the anchor and leave this bit intact. The
    /// engine checks is_anchor_dirty and explicitly clears it after settlement.
    anchor_dirty: bool,

    /// Content-reported total extent, which may exceed realized widget bounds.
    ///
    /// INV-STATE-3/INV-EXTENT-2 leave reporting with content; raw assignment neither
    /// clamps the offset nor marks an existing anchor dirty.
    pub content_extent: Size,

    /// Viewport extent supplied by the owning host's layout constraints.
    ///
    /// INV-STATE-4 does not make raw assignment a validation or clamping operation.
    pub viewport_extent: Size,
}

impl Default for ScrollState {
    /// Returns the same origin, zero extents and absent clean anchor as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollState {
    /// Creates an origin offset, zero extents, no anchor and a false dirty flag.
    pub const fn new() -> Self {
        Self {
            logical_offset:  Point { x: 0.0, y: 0.0 },
            anchor:          None,
            anchor_dirty:    false,
            content_extent:  Size::zero(),
            viewport_extent: Size::zero(),
        }
    }

    /// Returns each axis's `(content extent - viewport extent).max(0.0)`.
    ///
    /// This INV-STATE-2 bounds calculation does not modify or validate stored state.
    #[inline]
    pub fn max_scroll(&self) -> Point {
        Point::new((self.content_extent.width - self.viewport_extent.width).max(0.0), (self.content_extent.height - self.viewport_extent.height).max(0.0))
    }

    /// Applies current per-axis hard bounds without changing anchor or dirty state.
    #[inline]
    fn clamp_offset(&mut self) {
        let max = self.max_scroll();

        self.logical_offset.x = self.logical_offset.x.clamp(0.0, max.x);
        self.logical_offset.y = self.logical_offset.y.clamp(0.0, max.y);
    }

    /// Stores a content-reported extent without clamping the offset.
    ///
    /// A changed extent marks an existing anchor dirty before assignment; an equal
    /// extent leaves dirty state unchanged. This schedules no resolution or layout.
    pub fn set_content_extent(&mut self, extent: Size) {
        // Dirty an existing anchor only when the reported extent changes.
        if self.content_extent != extent {
            self.mark_anchor_dirty();
        }

        self.content_extent = extent;
    }

    /// Extends only content height, preserving offset, anchor and dirty state.
    ///
    /// INV-SCROLL-EXTEND-1 requires nonnegative `delta` in debug builds; the stored
    /// addition uses `delta.max(0.0)` in every build. Bounds queries reflect the
    /// new extent immediately, but this method performs no layout, realization,
    /// resolver call or notification.
    #[inline]
    pub fn extend_content_height(&mut self, delta: f32) {
        debug_assert!(delta >= 0.0, "INV-SCROLL-EXTEND-1 VIOLATION: delta must be >= 0, got {}", delta);
        self.content_extent.height += delta.max(0.0);
    }

    /// Extends only content width, preserving offset, anchor and dirty state.
    ///
    /// INV-SCROLL-EXTEND-1 is debug-asserted; the addition uses `delta.max(0.0)`.
    /// Like [`extend_content_height`](Self::extend_content_height), this does not
    /// clamp or invoke layout, realization, resolution or scheduling.
    #[inline]
    pub fn extend_content_width(&mut self, delta: f32) {
        debug_assert!(delta >= 0.0, "INV-SCROLL-EXTEND-1 VIOLATION: delta must be >= 0, got {}", delta);
        self.content_extent.width += delta.max(0.0);
    }

    /// Prepends height by increasing both content height and the Y offset.
    ///
    /// INV-SCROLL-PREPEND-1 debug-asserts nonnegative `delta`; both additions use
    /// `delta.max(0.0)`. X, anchor and dirty state remain unchanged, and no clamp
    /// or resolver runs. Content must apply the corresponding coordinate shift
    /// for the offset compensation to preserve the same visible items.
    #[inline]
    pub fn prepend_content_height(&mut self, delta: f32) {
        debug_assert!(delta >= 0.0, "INV-SCROLL-PREPEND-1 VIOLATION: delta must be >= 0, got {}", delta);
        let delta = delta.max(0.0);

        // INV-SCROLL-PREPEND-2: Compensate Y for the matching content-origin shift.
        self.logical_offset.y += delta;
        self.content_extent.height += delta;
    }

    /// Prepends width by increasing both content width and the X offset.
    ///
    /// INV-SCROLL-PREPEND-1 debug-asserts nonnegative `delta`; both additions use
    /// `delta.max(0.0)`. Y, anchor and dirty state remain unchanged, without
    /// clamping or resolution.
    #[inline]
    pub fn prepend_content_width(&mut self, delta: f32) {
        debug_assert!(delta >= 0.0, "INV-SCROLL-PREPEND-1 VIOLATION: delta must be >= 0, got {}", delta);
        let delta = delta.max(0.0);

        self.logical_offset.x += delta;
        self.content_extent.width += delta;
    }

    /// Trims height from the top and compensates Y with a zero lower bound.
    ///
    /// INV-SCROLL-TRIM-1 debug-asserts nonnegative `delta`. The amount is
    /// `delta.max(0.0).min(content_extent.height)`; Y becomes
    /// `(Y - amount).max(0.0)` and height decreases by that amount.
    /// There is no upper-bound clamp or anchor invalidation. X, anchor and dirty
    /// state remain unchanged; the caller handles removal of an anchor target.
    #[inline]
    pub fn trim_content_top(&mut self, delta: f32) {
        debug_assert!(delta >= 0.0, "INV-SCROLL-TRIM-1 VIOLATION: delta must be >= 0, got {}", delta);
        let delta = delta.max(0.0);
        let delta = delta.min(self.content_extent.height);

        // INV-SCROLL-TRIM-2/5: Compensate Y and shrink the corresponding extent.
        self.logical_offset.y = (self.logical_offset.y - delta).max(0.0);
        self.content_extent.height -= delta;
    }

    /// Trims bottom height and lowers Y only when it exceeds the new maximum.
    ///
    /// INV-SCROLL-TRIM-1 debug-asserts nonnegative `delta`; the amount is
    /// `delta.max(0.0).min(content_extent.height)`. This does not add a Y lower
    /// clamp or affect X, anchor or dirty state, and it invokes no resolver.
    #[inline]
    pub fn trim_content_bottom(&mut self, delta: f32) {
        debug_assert!(delta >= 0.0, "INV-SCROLL-TRIM-1 VIOLATION: delta must be >= 0, got {}", delta);
        let delta = delta.max(0.0);
        let delta = delta.min(self.content_extent.height);

        self.content_extent.height -= delta;

        // INV-SCROLL-TRIM-2: Lower Y only if the reduced extent puts it past the end.
        let max = self.max_scroll();
        if self.logical_offset.y > max.y {
            self.logical_offset.y = max.y;
        }
    }

    /// Trims left width and compensates X with a zero lower bound.
    ///
    /// INV-SCROLL-TRIM-1 debug-asserts nonnegative `delta`; the amount is
    /// `delta.max(0.0).min(content_extent.width)`. X becomes
    /// `(X - amount).max(0.0)`, without an upper clamp. Y, anchor and dirty state
    /// remain unchanged, and the caller retains target-invalidation ownership.
    #[inline]
    pub fn trim_content_left(&mut self, delta: f32) {
        debug_assert!(delta >= 0.0, "INV-SCROLL-TRIM-1 VIOLATION: delta must be >= 0, got {}", delta);
        let delta = delta.max(0.0).min(self.content_extent.width);

        self.logical_offset.x = (self.logical_offset.x - delta).max(0.0);
        self.content_extent.width -= delta;
    }

    /// Trims right width and lowers X only when it exceeds the new maximum.
    ///
    /// INV-SCROLL-TRIM-1 debug-asserts nonnegative `delta`; the amount is
    /// `delta.max(0.0).min(content_extent.width)`. This does not add an X lower
    /// clamp or affect Y, anchor or dirty state, and it invokes no resolver.
    #[inline]
    pub fn trim_content_right(&mut self, delta: f32) {
        debug_assert!(delta >= 0.0, "INV-SCROLL-TRIM-1 VIOLATION: delta must be >= 0, got {}", delta);
        let delta = delta.max(0.0).min(self.content_extent.width);

        self.content_extent.width -= delta;

        // INV-SCROLL-TRIM-2: Lower X only if the reduced extent puts it past the end.
        let max = self.max_scroll();
        if self.logical_offset.x > max.x {
            self.logical_offset.x = max.x;
        }
    }

    /// Clears an existing anchor only when the supplied predicate returns true.
    ///
    /// INV-ANCHOR-INV-2/3 preserve the offset, dirty flag and extents. With no
    /// anchor the predicate is not called; a false predicate preserves the anchor.
    /// No resolver, layout or realization is invoked by this operation.
    #[inline]
    pub fn invalidate_anchor_if<F>(&mut self, predicate: F)
    where
        F: FnOnce(&ScrollAnchor) -> bool,
    {
        if let Some(anchor) = &self.anchor {
            if predicate(anchor) {
                self.anchor = None;
            }
        }
    }

    /// Queries the existing anchor's content-space point without mutating this state.
    ///
    /// Calls [`AnchorResolver::resolve_anchor`] exactly once when an anchor exists,
    /// otherwise not at all. Failure returns `None` without invalidating the
    /// anchor; success is returned without clamping or viewport subtraction.
    /// The resolver's own behavior remains with its implementation.
    #[inline]
    pub fn resolve_anchor_position(&self, resolver: &dyn AnchorResolver) -> Option<Point> {
        let anchor = self.anchor.as_ref()?;
        resolver.resolve_anchor(anchor)
    }

    /// Resolves the current anchor once and immediately clamps the resulting offset.
    ///
    /// Calls the resolver directly, not through
    /// [`resolve_anchor_position`](Self::resolve_anchor_position). Each coordinate
    /// is the resolved point minus the anchor's viewport offset, clamped to current
    /// bounds. Returns false without mutation when no anchor exists or resolution
    /// fails; success returns true and preserves anchor, dirty state and extents.
    /// This explicit operation neither finds a nearest anchor nor schedules work.
    #[inline]
    pub fn jump_to_anchor(&mut self, resolver: &dyn AnchorResolver) -> bool {
        // INV-ANCHOR-JUMP-1: An absent anchor cannot supply a jump target.
        let anchor = match &self.anchor {
            Some(a) => a,
            None => return false,
        };

        // INV-ANCHOR-JUMP-2: Resolve directly once; failure preserves state.
        let resolved = match resolver.resolve_anchor(anchor) {
            Some(p) => p,
            None => return false,
        };

        let viewport_offset = anchor.viewport_offset;
        let target_x = resolved.x - viewport_offset.x;
        let target_y = resolved.y - viewport_offset.y;

        // INV-ANCHOR-JUMP-3: Assign the final coordinates against current bounds.
        let max = self.max_scroll();
        self.logical_offset.x = target_x.clamp(0.0, max.x);
        self.logical_offset.y = target_y.clamp(0.0, max.y);

        true
    }

    /// Reuses [`jump_to_anchor`](Self::jump_to_anchor) and optionally clears the anchor.
    ///
    /// Returns false for absence or failed resolution without clearing the anchor.
    /// After a successful jump, `clear_after` clears only the anchor, not its dirty
    /// flag. Extents remain unchanged and no scheduling is performed.
    #[inline]
    pub fn resolve_and_jump_anchor(&mut self, resolver: &dyn AnchorResolver, clear_after: bool) -> bool {
        // INV-ANCHOR-COMMIT-1: Skip the jump when no anchor is available.
        if self.anchor.is_none() {
            return false;
        }

        // INV-ANCHOR-COMMIT-1/4: Reuse the single-resolution jump implementation.
        let jumped = self.jump_to_anchor(resolver);

        // INV-ANCHOR-COMMIT-3: Failed resolution must preserve the anchor.
        if !jumped {
            return false;
        }

        // INV-ANCHOR-COMMIT-2: Retire only when successful clearing was requested.
        if clear_after {
            self.anchor = None;
        }

        true
    }

    /// Stores the viewport extent without clamping offsets or changing anchor state.
    ///
    /// A host can report provisional measurement extents without losing position.
    /// Use [`clamp_offset_on_resize`](Self::clamp_offset_on_resize) when current
    /// bounds must be applied explicitly.
    pub fn set_viewport_extent(&mut self, extent: Size) {
        self.viewport_extent = extent;
    }

    /// Clamps both offset axes against current extents, preserving anchor and dirty state.
    ///
    /// This immediate resize revalidation neither resolves an anchor nor schedules
    /// a later operation.
    #[inline]
    pub fn clamp_offset_on_resize(&mut self) {
        self.clamp_offset();
    }

    /// Enters absolute mode and clamps both supplied offset coordinates.
    ///
    /// Clears the anchor but leaves its dirty flag and both extents unchanged.
    pub fn set_offset(&mut self, offset: Point) {
        self.anchor = None;
        self.logical_offset = offset;
        self.clamp_offset();
    }

    /// Enters absolute mode and clamps only X, preserving Y and the dirty flag.
    ///
    /// The anchor is cleared; no full-point clamp or resolver is invoked.
    pub fn set_offset_x(&mut self, x: f32) {
        self.anchor = None;
        let max = self.max_scroll();
        self.logical_offset.x = x.clamp(0.0, max.x);
    }

    /// Enters absolute mode and clamps only Y, preserving X and the dirty flag.
    ///
    /// The anchor is cleared; no full-point clamp or resolver is invoked.
    pub fn set_offset_y(&mut self, y: f32) {
        self.anchor = None;
        let max = self.max_scroll();
        self.logical_offset.y = y.clamp(0.0, max.y);
    }

    /// Adds a delta in absolute mode, then clamps both offset axes.
    ///
    /// Clears the anchor without clearing its dirty flag or changing extents.
    // SPEC-HAL-131A INV-SCROLL-CORE-6 leaves content geometry with layout.
    pub fn scroll_by(&mut self, delta: Point) {
        self.anchor = None;
        self.logical_offset.x += delta.x;
        self.logical_offset.y += delta.y;
        self.clamp_offset();
    }

    /// Adds and clamps only X in absolute mode, leaving Y and dirty state intact.
    ///
    /// The anchor is cleared even when the delta produces no coordinate change.
    pub fn scroll_by_x(&mut self, dx: f32) {
        self.anchor = None;
        self.logical_offset.x += dx;
        let max = self.max_scroll();
        self.logical_offset.x = self.logical_offset.x.clamp(0.0, max.x);
    }

    /// Adds and clamps only Y in absolute mode, leaving X and dirty state intact.
    ///
    /// The anchor is cleared even when the delta produces no coordinate change.
    pub fn scroll_by_y(&mut self, dy: f32) {
        self.anchor = None;
        self.logical_offset.y += dy;
        let max = self.max_scroll();
        self.logical_offset.y = self.logical_offset.y.clamp(0.0, max.y);
    }

    /// Receives a linked point, preserving the local anchor and its dirty flag.
    ///
    /// INV-LINK-MODE-OFFSET-1 clamps against this surface's own bounds. Returns
    /// true and writes both clamped coordinates if either absolute difference
    /// from the stored offset is strictly greater than 0.001; otherwise neither
    /// coordinate is written. This tolerance is not token-based loop prevention,
    /// and the method does not publish an intent or coordinate other surfaces.
    #[inline]
    pub fn receive_linked_offset(&mut self, offset: Point) -> bool {
        // SPEC-HAL-133 INV-LINK-MODE-OFFSET-2 clamps linked offsets to the receiver's own scroll range.
        let max = self.max_scroll();
        let new_x = offset.x.clamp(0.0, max.x);
        let new_y = offset.y.clamp(0.0, max.y);

        let changed = (self.logical_offset.x - new_x).abs() > 0.001 || (self.logical_offset.y - new_y).abs() > 0.001;

        if changed {
            self.logical_offset.x = new_x;
            self.logical_offset.y = new_y;
        }

        changed
    }

    /// Receives linked Y, changing it only for a clamped difference above 0.001.
    ///
    /// Returns whether Y was assigned. X, anchor and dirty state are preserved;
    /// no publication, resolver or loop-prevention token is supplied.
    #[inline]
    pub fn receive_linked_offset_y(&mut self, y: f32) -> bool {
        let max = self.max_scroll();
        let new_y = y.clamp(0.0, max.y);
        let changed = (self.logical_offset.y - new_y).abs() > 0.001;

        if changed {
            self.logical_offset.y = new_y;
        }

        changed
    }

    /// Receives linked X, changing it only for a clamped difference above 0.001.
    ///
    /// Returns whether X was assigned. Y, anchor and dirty state are preserved;
    /// no publication, resolver or loop-prevention token is supplied.
    #[inline]
    pub fn receive_linked_offset_x(&mut self, x: f32) -> bool {
        let max = self.max_scroll();
        let new_x = x.clamp(0.0, max.x);
        let changed = (self.logical_offset.x - new_x).abs() > 0.001;

        if changed {
            self.logical_offset.x = new_x;
        }

        changed
    }

    /// Stores an anchor intent and sets its dirty flag without resolving or clamping.
    ///
    /// This existing hidden API supports host integration. Ordinary intent-named
    /// anchor creation belongs to ScrollArea; this method acquires no engine phase,
    /// target validity or scheduling authority.
    #[doc(hidden)]
    pub fn set_anchor(&mut self, anchor: ScrollAnchor) {
        self.anchor = Some(anchor);
        self.anchor_dirty = true;
    }

    /// Clears both anchor and dirty flag, preserving offset and extents.
    ///
    /// Unlike absolute offset operations, this explicitly retires dirty state too.
    pub fn clear_anchor(&mut self) {
        self.anchor = None;
        self.anchor_dirty = false;
    }

    /// Returns true only when an anchor exists and its dirty flag is set.
    ///
    /// This query does not resolve, mutate or schedule anything.
    #[inline]
    pub fn is_anchor_dirty(&self) -> bool {
        self.anchor.is_some() && self.anchor_dirty
    }

    /// Marks an existing anchor dirty without resolving it or scheduling a frame.
    ///
    /// With no anchor this leaves the stored flag unchanged. The engine's later
    /// dirty-gated settlement owns whether and when to consume that demand.
    #[inline]
    pub fn mark_anchor_dirty(&mut self) {
        if self.anchor.is_some() {
            self.anchor_dirty = true;
        }
    }

    /// Clears only the dirty flag; the host decides whether settlement succeeded.
    ///
    /// This neither resolves nor clears an anchor or changes the offset.
    #[inline]
    pub(crate) fn clear_anchor_dirty(&mut self) {
        self.anchor_dirty = false;
    }

    /// Resolves the stored anchor, trying one nearest replacement before absolute fallback.
    ///
    /// This helper does not check or clear the dirty flag. With no anchor it
    /// returns after the existing geometry-shape debug assertion. With an anchor,
    /// it first calls [`AnchorResolver::resolve_anchor`]; success subtracts the
    /// viewport offset and clamps both coordinates while preserving the anchor.
    ///
    /// On failure, it asks [`AnchorResolver::find_nearest_anchor`] once. If that
    /// replacement resolves, it is stored and its clamped coordinates are applied.
    /// Otherwise the anchor is cleared and the current offset is clamped. Extents
    /// and the dirty flag are preserved on every path.
    ///
    /// SPEC-HAL-133's geometry-only anchor has no origin metadata. This method is
    /// not the dirty-gated ScrollArea pipeline hook; effectful engine placement
    /// retains its post-layout/pre-paint owner under SPEC-HAL-131A/352. Calling this
    /// helper does not establish a legal phase or schedule work.
    pub fn resolve_anchor(&mut self, resolver: &dyn AnchorResolver) {
        // SPEC-HAL-133: Preserve the existing geometry-only anchor shape assertion.
        debug_assert!(
            std::mem::size_of::<ScrollAnchor>() == std::mem::size_of::<AnchorId>() + 2 * std::mem::size_of::<Point>(),
            "SPEC-HAL-133: ScrollAnchor must contain only target_id + two Points (no origin metadata)"
        );

        let Some(anchor) = self.anchor else { return };

        // SPEC-HAL-131A INV-ANCHOR-1 keeps the existing anchor when its target still resolves.
        if let Some(target_pos) = resolver.resolve_anchor(&anchor) {
            self.logical_offset.x = target_pos.x - anchor.viewport_offset.x;
            self.logical_offset.y = target_pos.y - anchor.viewport_offset.y;
            self.clamp_offset();
        } else {
            // Try a nearest identity only after the original target failed;
            // it must itself resolve before replacing the anchor and offset.
            if let Some(new_anchor) = resolver.find_nearest_anchor(&anchor) {
                if let Some(target_pos) = resolver.resolve_anchor(&new_anchor) {
                    self.logical_offset.x = target_pos.x - new_anchor.viewport_offset.x;
                    self.logical_offset.y = target_pos.y - new_anchor.viewport_offset.y;
                    self.anchor = Some(new_anchor);
                    self.clamp_offset();
                    return;
                }
            }

            // INV-ANCHOR-2: Failed replacement preserves position in absolute bounds.
            self.anchor = None;
            self.clamp_offset();
        }
    }

    /// Returns per-axis `offset <= 0.0` boundary tests without modifying the offset.
    ///
    /// INV-CHAIN-2 supplies boundary facts to the owner of nested chaining; this
    /// method neither routes input nor performs chaining.
    #[inline]
    pub fn at_start(&self) -> (bool, bool) {
        (self.logical_offset.x <= 0.0, self.logical_offset.y <= 0.0)
    }

    /// Returns per-axis `offset >= max_scroll` boundary tests.
    ///
    /// The current extents determine the maximum; this does not clamp or route input.
    #[inline]
    pub fn at_end(&self) -> (bool, bool) {
        let max = self.max_scroll();
        (self.logical_offset.x >= max.x, self.logical_offset.y >= max.y)
    }

    /// Tests independently whether each content extent exceeds its viewport extent.
    ///
    /// This raw comparison neither qualifies input nor changes stored geometry.
    #[inline]
    pub fn can_scroll(&self) -> (bool, bool) {
        (self.content_extent.width > self.viewport_extent.width, self.content_extent.height > self.viewport_extent.height)
    }

    /// Divides each offset by its maximum when that maximum is positive, else returns zero.
    ///
    /// INV-THUMB-1 derives the value directly from stored geometry. There is no
    /// additional clamp to 0..=1 or general invalid-input validation here.
    #[inline]
    pub fn scroll_fraction(&self) -> (f32, f32) {
        let max = self.max_scroll();
        let fx = if max.x > 0.0 { self.logical_offset.x / max.x } else { 0.0 };
        let fy = if max.y > 0.0 { self.logical_offset.y / max.y } else { 0.0 };
        (fx, fy)
    }

    /// Returns per-axis viewport/content ratios capped above at one.
    ///
    /// A nonpositive content extent yields one. Positive content uses the raw
    /// ratio's `min(1.0)`; this adds no lower clamp, minimum pixel thumb or
    /// general invalid-input guarantee.
    #[inline]
    pub fn thumb_fraction(&self) -> (f32, f32) {
        // INV-THUMB-2: Derive the horizontal fraction from the current width pair.
        let fx = if self.content_extent.width > 0.0 {
            (self.viewport_extent.width / self.content_extent.width).min(1.0)
        } else {
            1.0
        };

        // INV-THUMB-2: Derive the vertical fraction from the current height pair.
        let fy = if self.content_extent.height > 0.0 {
            (self.viewport_extent.height / self.content_extent.height).min(1.0)
        } else {
            1.0
        };

        (fx, fy)
    }
}

/// Copied viewport and offset values supplied to content through LayoutContext.
///
/// SPEC-HAL-131A's explicit content boundary replaces parent-tree or global
/// scroll discovery. This carrier performs no lookup, validation or clamping,
/// and does not prove that a copied viewport is fresh or already resolved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollViewportInfo {
    /// Supplied viewport width in the scroll host's logical coordinate system.
    pub viewport_width: f32,

    /// Supplied viewport height in the scroll host's logical coordinate system.
    pub viewport_height: f32,

    /// Copied horizontal content-space scroll offset.
    pub scroll_offset_x: f32,

    /// Copied vertical content-space scroll offset.
    pub scroll_offset_y: f32,
}

impl ScrollViewportInfo {
    /// Stores four supplied values without validation, lookup or offset clamping.
    pub const fn new(viewport_width: f32, viewport_height: f32, scroll_offset_x: f32, scroll_offset_y: f32) -> Self {
        Self {
            viewport_width,
            viewport_height,
            scroll_offset_x,
            scroll_offset_y,
        }
    }

    /// Copies the state's current viewport extents and logical offset as stored.
    ///
    /// No anchor is resolved and no bound or freshness check is performed.
    pub fn from_scroll_state(state: &ScrollState) -> Self {
        Self {
            viewport_width:  state.viewport_extent.width,
            viewport_height: state.viewport_extent.height,
            scroll_offset_x: state.logical_offset.x,
            scroll_offset_y: state.logical_offset.y,
        }
    }
}

/// Declared source category used by the local priority table.
///
/// SPEC-HAL-131A B.3 supplies gesture metadata. Constructing a variant neither
/// verifies physical input nor grants capture, routing or mutation authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GestureSource {
    /// Wheel-step source, assigned priority 3 by [`InputGesture::priority`].
    Wheel,

    /// Trackpad source, assigned priority 4 by [`InputGesture::priority`].
    Trackpad,

    /// Scrollbar-thumb source, assigned priority 5 by [`InputGesture::priority`].
    Thumb,

    /// Keyboard scroll source, assigned priority 2 by [`InputGesture::priority`].
    Keyboard,

    /// Programmatic scroll source, assigned priority 1 by [`InputGesture::priority`].
    Programmatic,
}

/// Declared event lifetime, stored without an automatic start/end mechanism.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GestureLifetime {
    /// A discrete intent, such as a wheel step or keyboard request.
    Discrete,

    /// A start/update/end sequence whose termination remains with the input owner.
    Continuous,
}

/// Source and lifetime metadata considered by [`GestureState`].
///
/// Priority depends only on source; lifetime is retained but not interpreted by
/// the arbitration methods. This record supplies no session or capture proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InputGesture {
    /// Declared source from which the fixed priority is derived.
    pub source: GestureSource,

    /// Declared lifetime; storing it does not automatically end a gesture.
    pub lifetime: GestureLifetime,
}

impl InputGesture {
    /// Maps Thumb/Trackpad/Wheel/Keyboard/Programmatic to 5/4/3/2/1.
    ///
    /// SPEC-HAL-131A G.1 uses larger values for strictly higher priority; the
    /// lifetime field does not participate in this calculation.
    pub fn priority(&self) -> u8 {
        match self.source {
            GestureSource::Thumb => 5,
            GestureSource::Trackpad => 4,
            GestureSource::Wheel => 3,
            GestureSource::Keyboard => 2,
            GestureSource::Programmatic => 1,
        }
    }
}

/// Per-axis accepted gesture metadata for local arbitration.
///
/// SPEC-HAL-131A's priority rule is applied by [`try_start`](Self::try_start).
/// Public field assignment bypasses that comparison. These records are not
/// capture/session owners and do not dispatch, cancel or release actual input.
/// `Default` and [`new`](Self::new) both start with neither axis occupied.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GestureState {
    /// Optional horizontal occupant, including a possible Programmatic gesture.
    pub horizontal: Option<InputGesture>,

    /// Optional vertical occupant, including a possible Programmatic gesture.
    pub vertical: Option<InputGesture>,
}

impl GestureState {
    /// Creates two unoccupied axes without starting an input session.
    pub const fn new() -> Self {
        Self {
            horizontal: None,
            vertical:   None,
        }
    }

    /// Tries each requested axis independently and returns its acceptance result.
    ///
    /// An empty requested axis accepts the gesture. An occupied one accepts only
    /// strictly higher priority, so equal priority is refused even for the same
    /// source. Unrequested axes remain unchanged and report false; one-axis
    /// acceptance does not imply the other. Lifetime is only stored metadata.
    /// Replacing a record performs no capture cancellation or input routing.
    pub fn try_start(&mut self, gesture: InputGesture, horizontal: bool, vertical: bool) -> (bool, bool) {
        let mut accepted_h = false;
        let mut accepted_v = false;

        // SPEC-HAL-131A INV-GESTURE-1 keeps one gesture in each axis slot.
        // INV-GESTURE-2: Apply strict priority only to the requested horizontal axis.
        if horizontal {
            if let Some(active) = &self.horizontal {
                if gesture.priority() > active.priority() {
                    self.horizontal = Some(gesture);
                    accepted_h = true;
                }
            } else {
                self.horizontal = Some(gesture);
                accepted_h = true;
            }
        }

        // INV-GESTURE-2: Apply the same rule independently to the requested vertical axis.
        if vertical {
            if let Some(active) = &self.vertical {
                if gesture.priority() > active.priority() {
                    self.vertical = Some(gesture);
                    accepted_v = true;
                }
            } else {
                self.vertical = Some(gesture);
                accepted_v = true;
            }
        }

        (accepted_h, accepted_v)
    }

    /// Clears every occupied axis whose source matches, regardless of lifetime.
    ///
    /// Both axes may be cleared. Other sources remain intact; no actual capture,
    /// session or input owner is released by this metadata operation.
    pub fn end(&mut self, source: GestureSource) {
        // Match the horizontal record independently of the vertical occupant.
        if matches!(self.horizontal, Some(g) if g.source == source) {
            self.horizontal = None;
        }

        // Match the vertical record independently of the horizontal occupant.
        if matches!(self.vertical, Some(g) if g.source == source) {
            self.vertical = None;
        }
    }

    /// Reports whether each axis is empty or already occupied by Programmatic.
    ///
    /// INV-INPUT-PRIORITY-STRICT leaves actual deferral/rejection to the input owner.
    /// This read-only query neither starts a gesture nor queues a request.
    pub fn allows_programmatic(&self) -> (bool, bool) {
        let h = self.horizontal.map_or(true, |g| g.source == GestureSource::Programmatic);
        let v = self.vertical.map_or(true, |g| g.source == GestureSource::Programmatic);
        (h, v)
    }

    /// Returns whether either axis is occupied, including Programmatic occupants.
    ///
    /// This does not establish a live physical gesture, capture or input session.
    pub fn has_active_gesture(&self) -> bool {
        self.horizontal.is_some() || self.vertical.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scroll_state_new() {
        let state = ScrollState::new();
        assert_eq!(state.logical_offset, Point::new(0.0, 0.0));
        assert!(state.anchor.is_none());
        assert_eq!(state.content_extent, Size::zero());
        assert_eq!(state.viewport_extent, Size::zero());
    }

    #[test]
    fn test_scroll_state_clamping() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(500.0, 1000.0));
        state.set_viewport_extent(Size::new(200.0, 300.0));

        // max = (300, 700)
        assert_eq!(state.max_scroll(), Point::new(300.0, 700.0));

        // Set within bounds
        state.set_offset(Point::new(100.0, 200.0));
        assert_eq!(state.logical_offset, Point::new(100.0, 200.0));

        // Set beyond max - should clamp
        state.set_offset(Point::new(1000.0, 2000.0));
        assert_eq!(state.logical_offset, Point::new(300.0, 700.0));

        // Set below min - should clamp
        state.set_offset(Point::new(-100.0, -200.0));
        assert_eq!(state.logical_offset, Point::new(0.0, 0.0));
    }

    #[test]
    fn test_scroll_by() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(500.0, 1000.0));
        state.set_viewport_extent(Size::new(200.0, 300.0));

        state.scroll_by(Point::new(50.0, 100.0));
        assert_eq!(state.logical_offset, Point::new(50.0, 100.0));

        state.scroll_by(Point::new(-25.0, 50.0));
        assert_eq!(state.logical_offset, Point::new(25.0, 150.0));

        // Scroll beyond bounds - should clamp
        state.scroll_by(Point::new(1000.0, 1000.0));
        assert_eq!(state.logical_offset, Point::new(300.0, 700.0));
    }

    #[test]
    fn test_anchor_mode_clears_on_absolute() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(500.0, 1000.0));
        state.set_viewport_extent(Size::new(200.0, 300.0));

        // Set anchor (using Point for axis-agnostic offsets)
        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 0.0));
        state.set_anchor(anchor);
        assert!(state.anchor.is_some());

        // Absolute scroll clears anchor
        state.set_offset(Point::new(100.0, 200.0));
        assert!(state.anchor.is_none());
    }

    #[test]
    fn test_scroll_fraction() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(500.0, 1000.0));
        state.set_viewport_extent(Size::new(200.0, 300.0));

        // At origin
        assert_eq!(state.scroll_fraction(), (0.0, 0.0));

        // At max
        state.set_offset(Point::new(300.0, 700.0));
        assert_eq!(state.scroll_fraction(), (1.0, 1.0));

        // At half
        state.set_offset(Point::new(150.0, 350.0));
        assert_eq!(state.scroll_fraction(), (0.5, 0.5));
    }

    #[test]
    fn test_thumb_fraction() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(500.0, 1000.0));
        state.set_viewport_extent(Size::new(200.0, 300.0));

        let (fx, fy) = state.thumb_fraction();
        assert!((fx - 0.4).abs() < 0.001); // 200/500
        assert!((fy - 0.3).abs() < 0.001); // 300/1000
    }

    #[test]
    fn test_boundary_detection() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(500.0, 1000.0));
        state.set_viewport_extent(Size::new(200.0, 300.0));

        // At start
        assert_eq!(state.at_start(), (true, true));
        assert_eq!(state.at_end(), (false, false));

        // At end
        state.set_offset(Point::new(300.0, 700.0));
        assert_eq!(state.at_start(), (false, false));
        assert_eq!(state.at_end(), (true, true));

        // In middle
        state.set_offset(Point::new(150.0, 350.0));
        assert_eq!(state.at_start(), (false, false));
        assert_eq!(state.at_end(), (false, false));
    }

    #[test]
    fn test_gesture_state_priority() {
        let mut gs = GestureState::new();

        // Start wheel gesture (vertical only)
        let wheel = InputGesture {
            source:   GestureSource::Wheel,
            lifetime: GestureLifetime::Discrete,
        };
        // try_start returns (accepted_h, accepted_v)
        assert_eq!(gs.try_start(wheel, false, true), (false, true));
        assert!(gs.vertical.is_some());

        // Programmatic should fail (lower priority)
        let prog = InputGesture {
            source:   GestureSource::Programmatic,
            lifetime: GestureLifetime::Discrete,
        };
        assert_eq!(gs.try_start(prog, false, true), (false, false));
        assert_eq!(gs.vertical.unwrap().source, GestureSource::Wheel);

        // Thumb should succeed (higher priority)
        let thumb = InputGesture {
            source:   GestureSource::Thumb,
            lifetime: GestureLifetime::Continuous,
        };
        assert_eq!(gs.try_start(thumb, false, true), (false, true));
        assert_eq!(gs.vertical.unwrap().source, GestureSource::Thumb);
    }

    #[test]
    fn test_allows_programmatic() {
        let mut gs = GestureState::new();
        assert_eq!(gs.allows_programmatic(), (true, true));

        let wheel = InputGesture {
            source:   GestureSource::Wheel,
            lifetime: GestureLifetime::Discrete,
        };
        gs.try_start(wheel, false, true);

        // Programmatic not allowed on Y axis while wheel active
        assert_eq!(gs.allows_programmatic(), (true, false));
    }

    // =========================================================================
    // Content Extension Contract Tests (INV-SCROLL-EXTEND-*)
    // =========================================================================

    #[test]
    fn test_extend_content_height_preserves_offset() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(400.0);

        let offset_before = state.logical_offset.y;
        state.extend_content_height(500.0);

        // INV-SCROLL-EXTEND-2: Offset unchanged
        assert_eq!(state.logical_offset.y, offset_before);
        // Content extent increased
        assert_eq!(state.content_extent.height, 1500.0);
        // max_scroll increased
        assert_eq!(state.max_scroll().y, 1300.0); // 1500 - 200
    }

    #[test]
    fn test_extend_content_height_does_not_touch_anchor() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        state.extend_content_height(500.0);

        // INV-SCROLL-EXTEND-3: Anchor not cleared
        assert!(state.anchor.is_some());
        assert_eq!(state.anchor.unwrap().target_id, AnchorId::new(42));
    }

    #[test]
    fn test_extend_content_height_zero_is_noop() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        state.extend_content_height(0.0);

        assert_eq!(state.content_extent.height, 1000.0);
    }

    #[test]
    fn test_extend_content_width_preserves_offset() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(1000.0, 400.0));
        state.set_viewport_extent(Size::new(200.0, 400.0));
        state.set_offset_x(400.0);

        let offset_before = state.logical_offset.x;
        state.extend_content_width(500.0);

        assert_eq!(state.logical_offset.x, offset_before);
        assert_eq!(state.content_extent.width, 1500.0);
    }

    // =========================================================================
    // Content Prepend Contract Tests (INV-SCROLL-PREPEND-*)
    // =========================================================================

    #[test]
    fn test_prepend_content_height_offset_compensation() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(400.0);

        let offset_before = state.logical_offset.y;
        state.prepend_content_height(500.0);

        // INV-SCROLL-PREPEND-2: Offset increased by delta
        assert_eq!(state.logical_offset.y, offset_before + 500.0);
        // Content extent increased
        assert_eq!(state.content_extent.height, 1500.0);
        // max_scroll = 1500 - 200 = 1300
        assert_eq!(state.max_scroll().y, 1300.0);
    }

    #[test]
    fn test_prepend_content_height_does_not_touch_anchor() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        state.prepend_content_height(500.0);

        // INV-SCROLL-PREPEND-3: Anchor not cleared
        assert!(state.anchor.is_some());
        assert_eq!(state.anchor.unwrap().target_id, AnchorId::new(42));
    }

    #[test]
    fn test_prepend_content_height_zero_is_noop() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(300.0);

        let offset_before = state.logical_offset.y;
        state.prepend_content_height(0.0);

        assert_eq!(state.content_extent.height, 1000.0);
        assert_eq!(state.logical_offset.y, offset_before);
    }

    #[test]
    fn test_prepend_content_width_offset_compensation() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(1000.0, 400.0));
        state.set_viewport_extent(Size::new(200.0, 400.0));
        state.set_offset_x(400.0);

        let offset_before = state.logical_offset.x;
        state.prepend_content_width(500.0);

        assert_eq!(state.logical_offset.x, offset_before + 500.0);
        assert_eq!(state.content_extent.width, 1500.0);
    }

    // =========================================================================
    // Content Trim Contract Tests (INV-SCROLL-TRIM-*)
    // =========================================================================

    #[test]
    fn test_trim_content_top_offset_compensation() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(400.0);

        state.trim_content_top(100.0);

        // INV-SCROLL-TRIM-2: Offset decreased by delta
        assert_eq!(state.logical_offset.y, 300.0);
        // Content extent shrinks
        assert_eq!(state.content_extent.height, 900.0);
        // max_scroll = 900 - 200 = 700
        assert_eq!(state.max_scroll().y, 700.0);
    }

    #[test]
    fn test_trim_content_top_clamps_to_zero() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(50.0);

        // Trim more than current offset
        state.trim_content_top(100.0);

        // INV-SCROLL-TRIM-2: Offset clamped to 0
        assert_eq!(state.logical_offset.y, 0.0);
        assert_eq!(state.content_extent.height, 900.0);
    }

    #[test]
    fn test_trim_content_bottom_offset_unchanged() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(300.0);

        state.trim_content_bottom(200.0);

        // INV-SCROLL-TRIM-2: Offset unchanged (not near bottom)
        assert_eq!(state.logical_offset.y, 300.0);
        // Content extent shrinks
        assert_eq!(state.content_extent.height, 800.0);
        // max_scroll = 800 - 200 = 600
        assert_eq!(state.max_scroll().y, 600.0);
    }

    #[test]
    fn test_trim_content_bottom_clamps_offset() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        // Scroll to max (800)
        state.set_offset_y(800.0);

        // Trim 300 from bottom
        state.trim_content_bottom(300.0);

        // New max = 700 - 200 = 500, offset must clamp
        assert_eq!(state.logical_offset.y, 500.0);
        assert_eq!(state.content_extent.height, 700.0);
    }

    #[test]
    fn test_trim_content_top_preserves_anchor() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        state.trim_content_top(100.0);

        // INV-SCROLL-TRIM-4: Anchor not mutated
        assert!(state.anchor.is_some());
        assert_eq!(state.anchor.unwrap().target_id, AnchorId::new(42));
    }

    #[test]
    fn test_trim_content_bottom_preserves_anchor() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(99), Point::new(0.0, 0.0), Point::new(0.0, 100.0));
        state.set_anchor(anchor);

        state.trim_content_bottom(200.0);

        // INV-SCROLL-TRIM-4: Anchor not mutated
        assert!(state.anchor.is_some());
        assert_eq!(state.anchor.unwrap().target_id, AnchorId::new(99));
    }

    #[test]
    fn test_trim_content_zero_is_noop() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(300.0);

        let offset_before = state.logical_offset.y;
        let content_before = state.content_extent.height;

        state.trim_content_top(0.0);
        assert_eq!(state.logical_offset.y, offset_before);
        assert_eq!(state.content_extent.height, content_before);

        state.trim_content_bottom(0.0);
        assert_eq!(state.logical_offset.y, offset_before);
        assert_eq!(state.content_extent.height, content_before);
    }

    // =========================================================================
    // Anchor Invalidation Contract Tests (INV-ANCHOR-INV-*)
    // =========================================================================

    #[test]
    fn test_invalidate_anchor_predicate_matches() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);
        assert!(state.anchor.is_some());

        // INV-ANCHOR-INV-2: Predicate returns true → anchor cleared
        state.invalidate_anchor_if(|a| a.target_id.0 == 42);
        assert!(state.anchor.is_none());
    }

    #[test]
    fn test_invalidate_anchor_predicate_fails() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        // INV-ANCHOR-INV-2: Predicate returns false → anchor preserved
        state.invalidate_anchor_if(|a| a.target_id.0 == 999);
        assert!(state.anchor.is_some());
        assert_eq!(state.anchor.unwrap().target_id, AnchorId::new(42));
    }

    #[test]
    fn test_invalidate_anchor_offset_unchanged() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(300.0);

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        let offset_before = state.logical_offset;

        // INV-ANCHOR-INV-3: No offset mutation
        state.invalidate_anchor_if(|_| true);

        assert_eq!(state.logical_offset, offset_before);
        assert!(state.anchor.is_none());
    }

    #[test]
    fn test_invalidate_anchor_no_anchor_is_noop() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(300.0);

        assert!(state.anchor.is_none());

        let offset_before = state.logical_offset;
        let content_before = state.content_extent;

        // INV-ANCHOR-INV-4: No anchor = no-op (predicate should not even be called)
        let mut predicate_called = false;
        state.invalidate_anchor_if(|_| {
            predicate_called = true;
            true
        });

        assert!(!predicate_called, "Predicate should not be called when no anchor");
        assert!(state.anchor.is_none());
        assert_eq!(state.logical_offset, offset_before);
        assert_eq!(state.content_extent, content_before);
    }

    #[test]
    fn test_invalidate_anchor_idempotent() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        // First call clears
        state.invalidate_anchor_if(|_| true);
        assert!(state.anchor.is_none());

        // INV-ANCHOR-INV-4: Second call is safe (no-op since anchor already gone)
        state.invalidate_anchor_if(|_| true);
        assert!(state.anchor.is_none());
    }

    #[test]
    fn test_invalidate_anchor_typical_trim_scenario() {
        let mut state = ScrollState::new();
        let item_height = 40.0;
        let initial_items = 100;
        state.set_content_extent(Size::new(400.0, initial_items as f32 * item_height));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(2000.0); // Viewing items 50-55

        // Anchor on item 30
        let anchor = ScrollAnchor::new(AnchorId::new(30), Point::new(0.0, 0.0), Point::new(0.0, 0.0));
        state.set_anchor(anchor);

        // Trim top 20 items (items 0-19 removed)
        let trimmed_items = 20u64;
        state.trim_content_top(trimmed_items as f32 * item_height);

        // Anchor at item 30 is still valid (30 >= 20), but now its ID should be
        // remapped conceptually. For this test we check that it survives trim.
        assert!(state.anchor.is_some());

        // Now invalidate if anchor was in trimmed range
        state.invalidate_anchor_if(|a| a.target_id.0 < trimmed_items);
        // Item 30 >= 20, so anchor should be preserved
        assert!(state.anchor.is_some());

        // Trim more (items 20-39 now removed, total 40 items gone)
        let more_trimmed = 20u64;
        state.trim_content_top(more_trimmed as f32 * item_height);
        let total_trimmed = trimmed_items + more_trimmed;

        // Now anchor at item 30 is in trimmed range (30 < 40)
        state.invalidate_anchor_if(|a| a.target_id.0 < total_trimmed);
        assert!(state.anchor.is_none(), "Anchor should be cleared when target is trimmed");
    }

    // =========================================================================
    // Anchor Resolution Read-Only Path Tests (INV-ANCHOR-RESOLVE-RO-*)
    // =========================================================================

    /// Test resolver that tracks call count and returns a fixed position
    struct CountingResolver {
        call_count: std::cell::Cell<usize>,
        result:     Option<Point>,
    }

    impl CountingResolver {
        fn new(result: Option<Point>) -> Self {
            Self {
                call_count: std::cell::Cell::new(0),
                result,
            }
        }

        fn calls(&self) -> usize {
            self.call_count.get()
        }
    }

    impl AnchorResolver for CountingResolver {
        fn resolve_anchor(&self, _anchor: &ScrollAnchor) -> Option<Point> {
            self.call_count.set(self.call_count.get() + 1);
            self.result
        }

        fn find_nearest_anchor(&self, _anchor: &ScrollAnchor) -> Option<ScrollAnchor> {
            None
        }
    }

    #[test]
    fn test_resolve_anchor_position_calls_resolver_once() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        let resolver = CountingResolver::new(Some(Point::new(100.0, 500.0)));

        // INV-ANCHOR-RESOLVE-RO-2: Resolver called exactly once
        let result = state.resolve_anchor_position(&resolver);

        assert_eq!(resolver.calls(), 1, "Resolver must be called exactly once");
        assert_eq!(result, Some(Point::new(100.0, 500.0)));
    }

    #[test]
    fn test_resolve_anchor_position_no_call_when_no_anchor() {
        let state = ScrollState::new();

        let resolver = CountingResolver::new(Some(Point::new(100.0, 500.0)));

        // INV-ANCHOR-RESOLVE-RO-2: Resolver not called when no anchor
        let result = state.resolve_anchor_position(&resolver);

        assert_eq!(resolver.calls(), 0, "Resolver must not be called when no anchor");
        assert!(result.is_none());
    }

    #[test]
    fn test_resolve_anchor_position_offset_unchanged() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(300.0);

        let offset_before = state.logical_offset;

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        let resolver = CountingResolver::new(Some(Point::new(100.0, 500.0)));

        // INV-ANCHOR-RESOLVE-RO-1: No offset mutation
        let _ = state.resolve_anchor_position(&resolver);

        assert_eq!(state.logical_offset, offset_before, "Offset must not change");
    }

    #[test]
    fn test_resolve_anchor_position_anchor_unchanged() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(10.0, 20.0), Point::new(30.0, 50.0));
        state.set_anchor(anchor);

        let resolver = CountingResolver::new(Some(Point::new(100.0, 500.0)));

        // INV-ANCHOR-RESOLVE-RO-1: No anchor mutation
        let _ = state.resolve_anchor_position(&resolver);

        assert!(state.anchor.is_some(), "Anchor must still exist");
        let a = state.anchor.unwrap();
        assert_eq!(a.target_id, AnchorId::new(42));
        assert_eq!(a.target_offset, Point::new(10.0, 20.0));
        assert_eq!(a.viewport_offset, Point::new(30.0, 50.0));
    }

    #[test]
    fn test_resolve_anchor_position_geometry_unchanged() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let content_before = state.content_extent;
        let viewport_before = state.viewport_extent;

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        let resolver = CountingResolver::new(Some(Point::new(100.0, 500.0)));

        // INV-ANCHOR-RESOLVE-RO-1: No geometry mutation
        let _ = state.resolve_anchor_position(&resolver);

        assert_eq!(state.content_extent, content_before, "Content extent must not change");
        assert_eq!(state.viewport_extent, viewport_before, "Viewport extent must not change");
    }

    #[test]
    fn test_resolve_anchor_position_returns_none_on_resolution_failure() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        // Resolver returns None (target not found)
        let resolver = CountingResolver::new(None);

        // INV-ANCHOR-RESOLVE-RO-4: Returns None, no invalidation
        let result = state.resolve_anchor_position(&resolver);

        assert!(result.is_none());
        assert!(state.anchor.is_some(), "Anchor must not be invalidated on resolution failure");
    }

    // =========================================================================
    // Anchor-Based Scroll Jump Tests (INV-ANCHOR-JUMP-*)
    // =========================================================================

    #[test]
    fn test_jump_to_anchor_succeeds_with_valid_anchor() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        // Anchor with viewport_offset = (0, 50) means target should appear 50px from top
        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        // Resolver returns target at (0, 500)
        let resolver = CountingResolver::new(Some(Point::new(0.0, 500.0)));

        let result = state.jump_to_anchor(&resolver);

        // Jump should succeed
        assert!(result, "Jump should succeed with valid anchor");

        // INV-ANCHOR-JUMP-3: Offset = resolved - viewport_offset = 500 - 50 = 450
        assert_eq!(state.logical_offset.y, 450.0);
    }

    #[test]
    fn test_jump_to_anchor_returns_false_when_no_anchor() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(100.0);

        assert!(state.anchor.is_none());

        let resolver = CountingResolver::new(Some(Point::new(0.0, 500.0)));

        // INV-ANCHOR-JUMP-1: No anchor = no jump
        let result = state.jump_to_anchor(&resolver);

        assert!(!result, "Jump should fail when no anchor");
        // Offset unchanged
        assert_eq!(state.logical_offset.y, 100.0);
        // Resolver not called
        assert_eq!(resolver.calls(), 0);
    }

    #[test]
    fn test_jump_to_anchor_returns_false_when_resolver_fails() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(100.0);

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        // Resolver returns None (target not found)
        let resolver = CountingResolver::new(None);

        let result = state.jump_to_anchor(&resolver);

        assert!(!result, "Jump should fail when resolver returns None");
        // Offset unchanged
        assert_eq!(state.logical_offset.y, 100.0);
    }

    #[test]
    fn test_jump_to_anchor_offset_computation() {
        let mut state = ScrollState::new();
        // Content larger than viewport in both dimensions to allow scrolling
        state.set_content_extent(Size::new(800.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        // max_scroll = (400, 1800)

        // Target at (30, 100) in content space, should appear at (10, 25) in viewport
        let anchor = ScrollAnchor::new(
            AnchorId::new(42),
            Point::new(0.0, 0.0),
            Point::new(10.0, 25.0), // viewport_offset
        );
        state.set_anchor(anchor);

        // Resolver returns target position
        let resolver = CountingResolver::new(Some(Point::new(30.0, 100.0)));

        state.jump_to_anchor(&resolver);

        // offset = resolved - viewport_offset
        // x = 30 - 10 = 20
        // y = 100 - 25 = 75
        assert_eq!(state.logical_offset.x, 20.0);
        assert_eq!(state.logical_offset.y, 75.0);
    }

    #[test]
    fn test_jump_to_anchor_clamps_correctly() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 1000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        // max_scroll = (0, 800)

        // Anchor that would result in negative offset
        let anchor = ScrollAnchor::new(
            AnchorId::new(1),
            Point::new(0.0, 0.0),
            Point::new(0.0, 100.0), // viewport_offset
        );
        state.set_anchor(anchor);

        // Resolver returns target at (0, 50) - offset would be 50 - 100 = -50
        let resolver = CountingResolver::new(Some(Point::new(0.0, 50.0)));

        state.jump_to_anchor(&resolver);

        // Clamped to 0
        assert_eq!(state.logical_offset.y, 0.0);

        // Now test clamping to max
        let anchor2 = ScrollAnchor::new(
            AnchorId::new(2),
            Point::new(0.0, 0.0),
            Point::new(0.0, 0.0), // viewport_offset
        );
        state.set_anchor(anchor2);

        // Resolver returns target at (0, 900) - would exceed max (800)
        let resolver2 = CountingResolver::new(Some(Point::new(0.0, 900.0)));

        state.jump_to_anchor(&resolver2);

        // Clamped to max
        assert_eq!(state.logical_offset.y, 800.0);
    }

    #[test]
    fn test_jump_to_anchor_preserves_anchor() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(10.0, 20.0), Point::new(30.0, 50.0));
        state.set_anchor(anchor);

        let resolver = CountingResolver::new(Some(Point::new(100.0, 500.0)));

        state.jump_to_anchor(&resolver);

        // INV-ANCHOR-JUMP-4: Anchor must still exist with same values
        assert!(state.anchor.is_some(), "Anchor must be preserved after jump");
        let a = state.anchor.unwrap();
        assert_eq!(a.target_id, AnchorId::new(42));
        assert_eq!(a.target_offset, Point::new(10.0, 20.0));
        assert_eq!(a.viewport_offset, Point::new(30.0, 50.0));
    }

    #[test]
    fn test_jump_to_anchor_calls_resolver_once() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        let resolver = CountingResolver::new(Some(Point::new(0.0, 500.0)));

        state.jump_to_anchor(&resolver);

        // INV-ANCHOR-JUMP-2: Resolver called exactly once
        assert_eq!(resolver.calls(), 1, "Resolver must be called exactly once");
    }

    #[test]
    fn test_jump_to_anchor_no_geometry_side_effects() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let content_before = state.content_extent;
        let viewport_before = state.viewport_extent;
        let max_before = state.max_scroll();

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        let resolver = CountingResolver::new(Some(Point::new(0.0, 500.0)));

        state.jump_to_anchor(&resolver);

        // INV-ANCHOR-JUMP-5: No side effects - geometry unchanged
        assert_eq!(state.content_extent, content_before);
        assert_eq!(state.viewport_extent, viewport_before);
        assert_eq!(state.max_scroll(), max_before);
    }

    // =========================================================================
    // Anchor Resolution Integration Tests (INV-ANCHOR-COMMIT-*)
    // =========================================================================

    #[test]
    fn test_resolve_and_jump_anchor_jump_preserve_anchor() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        let resolver = CountingResolver::new(Some(Point::new(0.0, 500.0)));

        // INV-ANCHOR-COMMIT-2: clear_after = false → anchor preserved
        let result = state.resolve_and_jump_anchor(&resolver, false);

        assert!(result, "Jump should succeed");
        assert!(state.anchor.is_some(), "Anchor must be preserved when clear_after = false");
        assert_eq!(state.anchor.unwrap().target_id, AnchorId::new(42));
    }

    #[test]
    fn test_resolve_and_jump_anchor_jump_clear_anchor() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        let resolver = CountingResolver::new(Some(Point::new(0.0, 500.0)));

        // INV-ANCHOR-COMMIT-2: clear_after = true → anchor cleared
        let result = state.resolve_and_jump_anchor(&resolver, true);

        assert!(result, "Jump should succeed");
        assert!(state.anchor.is_none(), "Anchor must be cleared when clear_after = true");
    }

    #[test]
    fn test_resolve_and_jump_anchor_resolver_failure_preserves_anchor() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(100.0);

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        let offset_before = state.logical_offset.y;

        // Resolver returns None (target not found)
        let resolver = CountingResolver::new(None);

        // INV-ANCHOR-COMMIT-3: Resolver failure does not clear anchor
        let result = state.resolve_and_jump_anchor(&resolver, true);

        assert!(!result, "Jump should fail when resolver returns None");
        assert!(state.anchor.is_some(), "Anchor must be preserved on resolver failure");
        assert_eq!(state.logical_offset.y, offset_before, "Offset must not change on failure");
    }

    #[test]
    fn test_resolve_and_jump_anchor_no_anchor_noop() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));
        state.set_offset_y(100.0);

        assert!(state.anchor.is_none());

        let offset_before = state.logical_offset.y;
        let resolver = CountingResolver::new(Some(Point::new(0.0, 500.0)));

        // No anchor = no jump
        let result = state.resolve_and_jump_anchor(&resolver, true);

        assert!(!result, "Should return false when no anchor");
        assert_eq!(state.logical_offset.y, offset_before, "Offset must not change");
        assert_eq!(resolver.calls(), 0, "Resolver must not be called when no anchor");
    }

    #[test]
    fn test_resolve_and_jump_anchor_resolver_called_once() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        let resolver = CountingResolver::new(Some(Point::new(0.0, 500.0)));

        state.resolve_and_jump_anchor(&resolver, true);

        // INV-ANCHOR-COMMIT-4: Resolver called exactly once
        assert_eq!(resolver.calls(), 1, "Resolver must be called exactly once");
    }

    #[test]
    fn test_resolve_and_jump_anchor_offset_correct() {
        let mut state = ScrollState::new();
        state.set_content_extent(Size::new(400.0, 2000.0));
        state.set_viewport_extent(Size::new(400.0, 200.0));

        // Anchor with viewport_offset = (0, 50) means target should appear 50px from top
        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 0.0), Point::new(0.0, 50.0));
        state.set_anchor(anchor);

        // Resolver returns target at (0, 500)
        let resolver = CountingResolver::new(Some(Point::new(0.0, 500.0)));

        state.resolve_and_jump_anchor(&resolver, false);

        // Offset = resolved - viewport_offset = 500 - 50 = 450
        assert_eq!(state.logical_offset.y, 450.0);
    }
}
