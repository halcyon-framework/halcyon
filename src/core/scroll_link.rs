//! Anchor-linked scroll intents and the engine's pending-intent queue.
//!
//! SPEC-HAL-133 places linked processing before layout (INV-LINK-ORDER-1/2) and
//! leaves resolution with the later anchor owner (INV-LINK-ORDER-3). These values
//! and queue methods neither enforce a frame phase nor perform layout,
//! realization, anchor resolution, direct widget calls or frame scheduling.
//!
//! Each ScrollArea stores its own group attachment. Engine processing drains the
//! queue, enumerates mounted surfaces and applies supplied anchors to matching
//! groups. [`ScrollLinkCoordinator`] holds no membership registry and performs no
//! fanout or publication. Absent anchors and missing targets remain consumer
//! concerns; the only declared mode here is [`ScrollSyncMode::AnchorSync`], with
//! no offset-based fallback.
//!
//! Accepted tokens are remembered across all groups in one coordinator until
//! [`ScrollLinkCoordinator::begin_frame`]. Draining preserves that seen set;
//! beginning a cycle clears it and discards any undrained payloads. The local
//! generator wraps, so its values are not lifetime-unique or permanently nonzero.
//! These descriptions preserve current behavior rather than select a new
//! exhaustion or token policy.
//!
//! [`ScrollIntent`] here is `core::scroll_link::ScrollIntent`, distinct from
//! `core::event::ScrollIntent`.

use crate::core::scroll_state::{ScrollAnchor, ScrollGroupId};

/// Requested axis selection carried by a linked-scroll intent.
///
/// Consumers interpret this metadata; constructing a variant does not route
/// input, qualify a gesture or mutate a scroll surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollAxis {
    /// Requests vertical anchor application by the consumer.
    Vertical,

    /// Requests horizontal anchor application by the consumer.
    Horizontal,

    /// Requests anchor application on both axes by the consumer.
    Both,
}

/// Declared linked-scroll synchronization mode.
///
/// The current public shape has only anchor synchronization. It provides no
/// offset-based mode or fallback, and the queue does not validate target geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollSyncMode {
    /// Carries an anchor for consumers to apply and resolve using their own geometry.
    ///
    /// INV-LINK-ANCHOR-1/2 leave absent or missing targets with the consumer;
    /// declaring this mode neither resolves an anchor nor turns absence into an offset.
    AnchorSync,
}

/// Complete payload queued for anchor-based linked scrolling.
///
/// The group key is supplied separately to [`ScrollLinkCoordinator::emit_intent`].
/// Constructors store caller-supplied values without token allocation, anchor
/// lookup or validation; an absent anchor is a valid payload. Cloning preserves
/// the token rather than issuing another one.
///
/// This is the linked-scroll payload, distinct from `core::event::ScrollIntent`.
/// Engine consumers retain target selection, local bounds and later resolution.
#[derive(Debug, Clone)]
pub struct ScrollIntent {
    /// Requested axis selection; the payload itself performs no axis routing.
    pub axis: ScrollAxis,

    /// Declared synchronization mode, currently only anchor synchronization.
    pub mode: ScrollSyncMode,

    /// Optional supplied anchor, retained even when absent or not yet resolvable.
    pub anchor: Option<ScrollAnchor>,

    /// Informational triggering delta; the queue does not apply it to geometry.
    pub delta: (f32, f32),

    /// Caller-supplied deduplication token, with no provenance or uniqueness check.
    ///
    /// [`ScrollLinkCoordinator::emit_intent`] compares this value against its
    /// coordinator-wide seen set. Zero is not rejected.
    pub token: u64,
}

impl ScrollIntent {
    /// Creates a Vertical AnchorSync payload while preserving the complete delta pair.
    ///
    /// A nonzero X delta does not select Horizontal or Both. The supplied token
    /// and optional anchor are stored unchanged, without allocation or validation.
    pub fn anchor_sync(anchor: Option<ScrollAnchor>, delta: (f32, f32), token: u64) -> Self {
        Self {
            axis: ScrollAxis::Vertical,
            mode: ScrollSyncMode::AnchorSync,
            anchor,
            delta,
            token,
        }
    }

    /// Creates a Vertical AnchorSync payload with delta `(0.0, delta_y)`.
    ///
    /// The supplied token and optional anchor are stored unchanged. This neither
    /// allocates a token nor validates or resolves the anchor, including `None`.
    pub fn vertical_anchor_sync(anchor: Option<ScrollAnchor>, delta_y: f32, token: u64) -> Self {
        Self {
            axis: ScrollAxis::Vertical,
            mode: ScrollSyncMode::AnchorSync,
            anchor,
            delta: (0.0, delta_y),
            token,
        }
    }

    /// Creates a Horizontal AnchorSync payload with delta `(delta_x, 0.0)`.
    ///
    /// The supplied token and optional anchor are stored unchanged. This neither
    /// allocates a token nor validates or resolves the anchor, including `None`.
    pub fn horizontal_anchor_sync(anchor: Option<ScrollAnchor>, delta_x: f32, token: u64) -> Self {
        Self {
            axis: ScrollAxis::Horizontal,
            mode: ScrollSyncMode::AnchorSync,
            anchor,
            delta: (delta_x, 0.0),
            token,
        }
    }
}

/// Accepted group/payload pair awaiting a drain or the next cycle's clearing.
#[derive(Debug, Clone)]
struct PendingIntent {
    /// Supplied group key; storing it does not register surface membership.
    group_id: ScrollGroupId,

    /// Complete accepted payload, including any absent anchor and raw token.
    intent: ScrollIntent,
}

/// Engine-owned pending queue with coordinator-wide seen-token suppression.
///
/// [`new`](Self::new) and `Default` create independent empty state with the next
/// generated token set to one. The caller owns this instance's lifetime and cycle
/// boundaries; no globals or automatic frame callbacks connect instances.
///
/// INV-LINK-LOOP-1/2 are supported locally by rejecting tokens already accepted
/// since [`begin_frame`](Self::begin_frame), across groups. The generator wraps;
/// it does not guarantee lifetime uniqueness or reserve zero. Tokens supplied
/// directly to an intent need not have come from this instance.
///
/// The engine's linked-processing path enumerates surfaces and matches their
/// group attachments. This queue owns neither that membership nor publication,
/// target fanout, geometry, resolver execution or phase scheduling. Each surface
/// retains its own ScrollState under FORBID-LINK-SHARED-STATE; widgets do not
/// coordinate with one another under FORBID-LINK-WIDGET-COORDINATION.
pub struct ScrollLinkCoordinator {
    /// Value returned by the next generate_token call, advanced with wrapping_add.
    next_token: u64,

    /// Accepted pairs in insertion order, consumed by drain or discarded by begin_frame.
    pending_intents: Vec<PendingIntent>,

    /// Accepted tokens across all groups, retained after draining until begin_frame.
    seen_tokens: Vec<u64>,
}

impl Default for ScrollLinkCoordinator {
    /// Creates independent empty state with next token one, like [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollLinkCoordinator {
    /// Creates empty pending/seen lists and a per-instance token counter starting at one.
    ///
    /// Construction neither issues a token nor registers surfaces or schedules work.
    pub const fn new() -> Self {
        Self {
            next_token:      1, // Starts at 1; wrapping generation can return 0.
            pending_intents: Vec::new(),
            seen_tokens:     Vec::new(),
        }
    }

    /// Clears both seen tokens and pending intents, retaining the next-token counter.
    ///
    /// Every undrained payload is discarded. INV-LINK-LOOP-1's new seen cycle is
    /// caller-established; this method applies no phase guard or automatic frame hook.
    pub fn begin_frame(&mut self) {
        self.seen_tokens.clear();
        self.pending_intents.clear();
    }

    /// Returns the current counter and advances it with `wrapping_add(1)`.
    ///
    /// The first return is one; overflow wraps through zero. Values are not
    /// lifetime-unique or strictly increasing across wrap. This neither marks
    /// the returned token seen nor enqueues an intent.
    pub fn generate_token(&mut self) -> u64 {
        let token = self.next_token;
        self.next_token = self.next_token.wrapping_add(1);
        token
    }

    /// Peeks the value [`generate_token`](Self::generate_token) would return next.
    ///
    /// This does not advance the counter or change pending/seen state, and does
    /// not report the last issued token.
    pub fn current_token(&self) -> u64 {
        self.next_token
    }

    /// Queues a complete group/payload pair unless its token is already seen.
    ///
    /// Token membership is coordinator-wide, not keyed by group. A duplicate
    /// returns before enqueueing; otherwise the token is recorded and the pair
    /// is appended in insertion order. No anchor, mode, token provenance or target
    /// is validated, so payloads with `None` anchors can be queued.
    ///
    /// This performs no fanout, publication, resolver call or scheduling and
    /// returns no admission receipt.
    pub fn emit_intent(&mut self, group_id: ScrollGroupId, intent: ScrollIntent) {
        // INV-LINK-LOOP-1: Suppress this cycle's accepted token across every group.
        // SPEC-HAL-133 INV-LINK-LOOP-2 uses the shared token to stop repeat group intents.
        if self.seen_tokens.contains(&intent.token) {
            return;
        }

        self.seen_tokens.push(intent.token);
        self.pending_intents.push(PendingIntent { group_id, intent });
    }

    /// Tests whether a token was accepted since the last [`begin_frame`](Self::begin_frame).
    ///
    /// Draining does not remove it. Merely generating a token does not mark it seen.
    pub fn has_seen_token(&self, token: u64) -> bool {
        self.seen_tokens.contains(&token)
    }

    /// Consumes pending pairs in insertion order, returning every complete intent.
    ///
    /// The result is `Vec<(ScrollGroupId, ScrollIntent)>`, not a target or anchor
    /// list. The pending queue becomes empty; seen tokens and the counter remain.
    /// No anchors are filtered or resolved, and no widgets are selected or called.
    ///
    /// INV-LINK-ORDER-1/2/3 place engine consumption before layout without resolver
    /// execution here. This method does not itself enforce the phase; absent
    /// anchors and missing-target handling remain with the engine/consumer owners.
    pub fn drain_intents(&mut self) -> Vec<(ScrollGroupId, ScrollIntent)> {
        self.pending_intents.drain(..).map(|p| (p.group_id, p.intent)).collect()
    }

    /// Counts accepted pairs not yet drained or discarded by begin_frame.
    ///
    /// This is a queued-intent count, not a recipient, delivery or target count.
    pub fn pending_count(&self) -> usize {
        self.pending_intents.len()
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{math::Point, scroll_state::AnchorId};

    #[test]
    fn test_scroll_group_id_equality() {
        let g1 = ScrollGroupId::new(1);
        let g2 = ScrollGroupId::new(1);
        let g3 = ScrollGroupId::new(2);

        assert_eq!(g1, g2);
        assert_ne!(g1, g3);
    }

    #[test]
    fn test_coordinator_token_generation() {
        let mut coord = ScrollLinkCoordinator::new();
        assert_eq!(coord.current_token(), 1);

        let t1 = coord.generate_token();
        assert_eq!(t1, 1);
        assert_eq!(coord.current_token(), 2);

        let t2 = coord.generate_token();
        assert_eq!(t2, 2);
        assert_eq!(coord.current_token(), 3);
    }

    #[test]
    fn test_loop_prevention_same_token_dropped() {
        let mut coord = ScrollLinkCoordinator::new();
        coord.begin_frame();

        let token = coord.generate_token();
        let group = ScrollGroupId::new(1);

        let intent1 = ScrollIntent::vertical_anchor_sync(None, 10.0, token);
        let intent2 = ScrollIntent::vertical_anchor_sync(None, 20.0, token);

        coord.emit_intent(group, intent1);
        coord.emit_intent(group, intent2); // Same token, should be dropped

        let intents = coord.drain_intents();
        assert_eq!(intents.len(), 1, "Second intent with same token should be dropped");
    }

    #[test]
    fn test_missing_anchor_is_noop() {
        let mut coord = ScrollLinkCoordinator::new();
        coord.begin_frame();

        let token = coord.generate_token();
        let group = ScrollGroupId::new(1);

        // Intent with no anchor
        let intent = ScrollIntent::anchor_sync(None, (0.0, 10.0), token);
        coord.emit_intent(group, intent);

        let intents = coord.drain_intents();
        assert_eq!(intents.len(), 1);

        // The anchor is None - consumer should no-op
        assert!(intents[0].1.anchor.is_none());
    }

    #[test]
    fn test_anchor_propagation() {
        let mut coord = ScrollLinkCoordinator::new();
        coord.begin_frame();

        let token = coord.generate_token();
        let group = ScrollGroupId::new(1);

        let anchor = ScrollAnchor::new(AnchorId::new(42), Point::new(0.0, 50.0), Point::new(0.0, 100.0));

        let intent = ScrollIntent::vertical_anchor_sync(Some(anchor), 10.0, token);
        coord.emit_intent(group, intent);

        let intents = coord.drain_intents();
        assert_eq!(intents.len(), 1);
        assert_eq!(intents[0].0, group);
        assert!(intents[0].1.anchor.is_some());

        let propagated = intents[0].1.anchor.as_ref().unwrap();
        assert_eq!(propagated.target_id.0, 42);
    }

    #[test]
    fn test_multi_target_deterministic() {
        let mut coord = ScrollLinkCoordinator::new();
        coord.begin_frame();

        let group1 = ScrollGroupId::new(1);
        let group2 = ScrollGroupId::new(2);

        // Emit intents for two different groups
        let token1 = coord.generate_token();
        let token2 = coord.generate_token();

        coord.emit_intent(group1, ScrollIntent::vertical_anchor_sync(None, 10.0, token1));
        coord.emit_intent(group2, ScrollIntent::vertical_anchor_sync(None, 20.0, token2));

        let intents = coord.drain_intents();
        assert_eq!(intents.len(), 2);

        // Order is deterministic (insertion order)
        assert_eq!(intents[0].0, group1);
        assert_eq!(intents[1].0, group2);
    }

    #[test]
    fn test_begin_frame_clears_state() {
        let mut coord = ScrollLinkCoordinator::new();

        // First frame
        let token = coord.generate_token();
        coord.emit_intent(ScrollGroupId::new(1), ScrollIntent::anchor_sync(None, (0.0, 0.0), token));

        assert_eq!(coord.pending_count(), 1);
        assert!(coord.has_seen_token(token));

        // New frame clears state
        coord.begin_frame();

        assert_eq!(coord.pending_count(), 0);
        assert!(!coord.has_seen_token(token));

        // Same token can be used again
        coord.emit_intent(ScrollGroupId::new(1), ScrollIntent::anchor_sync(None, (0.0, 0.0), token));
        assert_eq!(coord.pending_count(), 1);
    }

    #[test]
    fn test_bidirectional_link_loop_prevention() {
        // Test A ↔ B scenario
        let mut coord = ScrollLinkCoordinator::new();
        coord.begin_frame();

        let group = ScrollGroupId::new(1);
        let token = coord.generate_token();

        // A scrolls, emits intent
        let intent_from_a = ScrollIntent::vertical_anchor_sync(None, 10.0, token);
        coord.emit_intent(group, intent_from_a);

        // B receives intent, tries to emit back with same token (simulating echo)
        let intent_from_b = ScrollIntent::vertical_anchor_sync(None, 10.0, token);
        coord.emit_intent(group, intent_from_b);

        // Only one intent should be queued (the loop is broken)
        let intents = coord.drain_intents();
        assert_eq!(intents.len(), 1, "Bidirectional loop must be prevented");
    }
}
