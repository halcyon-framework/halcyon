# RFC-HAL-190: Authority Projection & Composite Widget Coordination

**Status:** Draft
**Layer:** Core Architecture / Widget Model
**Audience:** Engine, Widget Tree, Layout, Event Routing
**Supersedes:** Conceptual scope previously attempted in RFC-E series
**Related:** RFC-HAL-001, RFC-HAL-002, RFC-HAL-079, RFC-HAL-145, RFC-HAL-150

---

## 1. Purpose

This RFC defines the missing architectural primitive required to build complex, composite widgets in Halcyon without:

- monolithic widgets,
- duplicated layout systems,
- scroll compensation,
- hidden UI trees,
- or parallel component architectures.

The primitive is called **Authority Projection**.

Authority Projection allows a single parent widget to own authoritative state and expose controlled, phase-bound access to that state to multiple child widgets, while preserving all Halcyon constitutional invariants.

This RFC exists to permanently close the design gap that caused repeated compensation attempts (including the deprecated RFC-E series).

---

## 2. Problem Statement

Halcyon enforces:

- a single widget tree,
- a single layout system,
- strict phase separation,
- single-owner state authority.

However, prior to this RFC, Halcyon lacked a lawful mechanism for:

- a parent widget owning shared state, and
- multiple child widgets reading that state concurrently, and
- children expressing mutation intent without shared ownership.

This limitation made correct implementations of composite structures (e.g. headers + bodies + footers, synchronized views, shared filters) impossible without architectural violations.

---

## 3. Definitions

### 3.1 Authority

Authority is any state that is:

- owned by exactly one widget,
- semantically authoritative (geometry, selection, predicates, focus, etc.),
- read by other widgets,
- mutated only by the owner.

Examples:

- tabular column geometry,
- selection sets,
- search predicates,
- shared cursors or domains.

---

### 3.1.1 Authority Qualification Filter

Before introducing an authority, ALL of the following must be true:

1. **Multiple consumers**: More than one widget needs to read this state independently.

2. **Independent lifetime**: The state remains meaningful even if some consumers disappear.

3. **Semantic weight**: The state represents meaning, not presentation (selection, predicates, domains, geometry models).

4. **Single lawful owner**: There is exactly one widget that can legitimately own and mutate it.

If ANY of these is false → the state is NOT an authority.

**INV-AUTH-QUALIFY-1:**
State that fails the qualification filter MUST NOT be modeled as authority.

---

### 3.1.2 What Is Not Authority

The following MUST remain local widget state, never authority:

- hover state
- pressed state
- animation progress
- scroll offsets
- transient hit-test results
- temporary drag state
- visual interpolation
- layout bookkeeping

These are:

- mechanical (not semantic),
- ephemeral (not persistent),
- phase-local (not cross-phase).

Turning any of these into authorities is a design failure.

**INV-AUTH-NOT-MECHANICAL:**
Mechanical, ephemeral, or phase-local state MUST NOT be modeled as authority.

---

### 3.1.3 Typical Authority Axes

Real UI systems have a small, bounded number of semantic authority axes:

- selection
- structure / hierarchy
- filtering / predicates
- time / domain
- focus
- geometry models (when shared)

If you are tempted to create dozens of authorities, either:

- ownership is unclear, or
- semantics are not properly factored.

Authorities are coarse, not fine-grained.

---

### 3.2 Authority Owner

The Authority Owner is a widget that:

- owns authoritative state,
- is responsible for mutating it,
- is responsible for invalidation.

There is exactly one owner per authority.

---

### 3.3 Authority Projection

An Authority Projection is a read-only, phase-scoped view into parent-owned authority, made available to child widgets by the engine.

Projections:

- do not transfer ownership,
- do not extend lifetime,
- do not allow direct mutation.

---

### 3.4 Intent

An Intent is a structured request emitted by a child widget to express desired semantic change, without performing mutation.

Examples:

- select row,
- resize column,
- toggle flag,
- change filter.

Intents are processed only by the authority owner.

---

## 4. Core Design Principle

Composite widgets coordinate through shared authority, not shared layout or hidden UI structure.

- Layout remains hierarchical and dumb.
- State remains centralized and authoritative.
- Children cooperate by reading the same truth, not by coordinating geometry.

---

## 4A. Sovereign Widgets vs Composite Containers

### 4A.1 The Distinction

A **sovereign widget** owns authority. It:

- owns semantic state (TabularSubstrate, SelectionSet, etc.),
- processes intents,
- decides invalidation,
- defines semantics.

A **composite container** is a structural grouping that:

- has no semantic ownership,
- routes events mechanically,
- provides layout coordination only.

**INV-SOVEREIGN-1:**
ListView, TreeView, and similar complex widgets are sovereign — not composite containers.

---

### 4A.2 Sovereign Widgets Have Internal Structure

Sovereignty does NOT mean:

- one paint function,
- one event handler,
- one giant rect,
- one private layout system.

Those are implementation smells.

A sovereign widget:

- is the semantic root,
- but may materialize as a small, ordinary widget subtree.

Header, body, footer of a ListView are:

- intentionally separate widgets,
- with real layout rects,
- with clear responsibilities,
- with zero shared ownership.

They are not peers. They are organs of a single semantic entity.

---

### 4A.3 The Correct Mental Model

**INV-SOVEREIGN-2:**
A sovereign widget is a single semantic entity whose physical realization is a fixed internal widget topology.

Externally: ListView behaves like one widget.
Internally: It expands into multiple child widgets.
Semantically: Authority lives only at the root.
Mechanically: Children are normal widgets — no cheats.

This avoids both:

- monolithic god-widgets (reimplementing layout, scroll, hit-testing),
- fake component containers (leaking authority, unclear ownership, implicit coordination).

---

### 4A.4 The Decisive Test

Ask: "If I replace ListView with something else, what disappears?"

Correct answer:

- selection semantics
- column model
- intent processing
- shared truth

Incorrect answer:

- header widget
- scroll area
- footer widget

Those are implementation details.

If the authority goes away, the ListView is gone — even if the child widgets remain.

---

## 5. Authority Projection Model

### 5.1 Single Ownership

**INV-AUTH-SINGLE-OWNER:**
An authority MUST have exactly one owner.

Forbidden:

- shared ownership,
- cloning,
- Rc, Arc, RefCell for authority state,
- cross-widget mutation.

---

### 5.2 Engine-Injected Access

**INV-AUTH-INJECTION:**
Authority access is never constructed by widgets.

- Projections are injected by the engine during phase execution.
- Widgets cannot fabricate or persist them.

---

### 5.3 Phase-Bound Validity

**INV-AUTH-PHASE-BOUND:**
Authority projections are valid only during the phase in which they are issued.

Allowed:

- Layout phase: read
- Event phase: read + emit intents
- Paint phase: read

Forbidden:

- storing projections,
- cross-phase usage,
- async usage.

Violations MUST fail loudly.

---

### 5.4 Read-Only Semantics

**INV-AUTH-READ-ONLY:**
Child widgets MUST NOT mutate authority directly.

All mutation flows through:

- intent emission,
- owner processing,
- deferred mutation phase.

---

## 6. Intent Routing

### 6.1 Intent Emission

- Intents may be emitted only during event handling.
- Children push intents into a buffer owned by the authority owner.

No bubbling.
No callbacks.
No cross-child communication.

---

### 6.2 Intent Processing

Intents are processed by the authority owner during deferred mutation.

The owner:

- validates,
- orders,
- merges,
- clamps,
- or rejects intents.

Only the owner mutates state.

---

### 6.3 Invalidation

After mutation, the owner is responsible for marking:

- layout dirty if geometry changed,
- paint dirty if visuals changed.

Children do not self-invalidate.

---

## 7. Layout & Positioning Rules

### 7.1 Layout Ownership

**INV-LAYOUT-SINGLE-SYSTEM:**
There is exactly one layout system.

- Parent widgets assign rects.
- Children stay within assigned rects.
- No child computes sibling geometry.

---

### 7.2 Composite Positioning

A composite widget:

- receives one rect,
- subdivides it into child rects using normal layout rules,
- assigns real, owned layout space to each child.

No compensation.
No transforms.
No hidden offsets.

---

### 7.3 Scroll Isolation

**INV-SCROLL-SOVEREIGNTY:**

- ScrollArea is the sole owner of scroll mechanics.
- Scroll is a viewport transform, not a layout mutation.
- Scroll state is not part of authority projection.

Children:

- never apply scroll math,
- never compensate coordinates,
- never mutate scroll state.

---

## 8. Window Resize Semantics

On window resize:

1. Layout is invalidated globally.
2. New rects are assigned top-down.
3. Authority state remains unchanged.
4. ScrollAreas clamp offsets if needed.
5. Children re-read authority during paint.

Resize affects geometry only, never semantic state.

---

## 9. Performance Model

- Rect reassignment is O(1).
- Authority reads are O(1).
- No notification graphs.
- No subscriptions.
- No recomputation unless authority actually changes.

This is the cheapest correct model.

---

### 9.1 Complexity Scaling

**INV-SCALE-1:**
Internal interaction complexity grows linearly with the number of authorities, not exponentially with widget connections.

Compare costs:

**Composite-centric design (FORBIDDEN):**

- N widgets
- N×(N−1) coordination paths
- hidden coupling
- exponential failure modes

**Authority-centric design (REQUIRED):**

- N widgets
- M authorities (M ≪ N)
- N×M read paths
- zero peer coupling

The authority model is strictly cheaper and more stable.

---

### 9.2 When Interaction Grows Complex

When internal interaction becomes more complex:

- you add authorities (if they pass the qualification filter),
- you do NOT add composites,
- you do NOT add routing,
- you do NOT add containers.

The model does not change. Only the number of authorities does.

Widgets do not talk to other widgets. They talk to truth.

---

## 10. Explicitly Forbidden Patterns

**FORBID-AUTH-STORAGE:**
Children storing authority projections.

**FORBID-AUTH-DIRECT-MUTATION:**
Children mutating authority directly.

**FORBID-PARALLEL-UI-TREES:**
Hidden component trees, containers, panels with internal layout.

**FORBID-SCROLL-COMPENSATION:**
Manual scroll offsets in layout, paint, or hit-test.

**FORBID-WIDGET-COUPLING:**
Widgets directly accessing sibling or parent widgets.

**FORBID-CYCLIC-AUTHORITY:**
Cyclic semantic dependencies between authorities (A mutates B while B mutates A in the same frame).

If you encounter what appears to be a cyclic dependency:

- you MUST introduce a new authority that linearizes the dependency,
- you MUST NOT add callbacks or bidirectional communication.

Cyclic dependencies are unresolvable without nondeterminism.

**FORBID-AUTHORITY-INFLATION:**
Creating authorities for state that fails the qualification filter (Section 3.1.1).

If tempted to create dozens of authorities, ownership is unclear or semantics are not properly factored. Authorities are coarse, not fine-grained.

---

## 11. Relationship to Deprecated RFC-E Series

The RFC-E series attempted to solve composite coordination by introducing:

- containers,
- panels,
- component systems,
- parallel lifecycles.

Those approaches are now obsolete.

This RFC provides the correct resolution point inside the widget model itself.

RFC-E documents are superseded and should be archived as historical context only.

---

## 12. Canonical Examples (Non-Normative)

### 12.1 Single Authority: ListView

ListView with header / body / footer sharing column authority (TabularSubstrate).

- **Authority**: TabularSubstrate (columns, selection, focus)
- **Owner**: ListView
- **Readers**: HeaderWidget, BodyWidget, FooterWidget
- **Intents**: SelectRowIntent, ResizeColumnIntent, etc.

---

### 12.2 Multiple Authorities: Coordinated Editor Panel

A more complex example with query editor, result list, preview panel, timeline, status bar:

**Authorities:**

- QueryAuthority — owns query text, parse state, errors
- ResultAuthority — owns filtered result set
- TimelineAuthority — owns current time window / cursor
- SelectionAuthority — shared selection across panels (optional)

**Ownership:**

- QueryEditor widget owns QueryAuthority
- ResultController widget owns ResultAuthority
- Timeline widget owns TimelineAuthority

None of these widgets "own the composite." They own truth.

**Example flow — Typing in query editor:**

1. QueryEditor child emits UpdateQueryIntent
2. QueryEditor mutates QueryAuthority
3. QueryEditor invalidates paint + layout if needed
4. ResultController reads updated query authority
5. ResultController recomputes results (during its mutation phase)
6. ResultController invalidates itself
7. Result list repaints

No widget talks to another widget. They all talk to truth.

**Example flow — Clicking a result:**

1. Result list emits SelectResultIntent
2. ResultController updates SelectionAuthority
3. Preview panel reads selection
4. Timeline reads selection
5. Both repaint

Still no cross-widget calls.

---

### 12.3 The Pattern

All are instances of the same pattern:

- authority owners control semantic truth,
- readers project authority during phases,
- intents express desired change,
- no widget-to-widget communication.

---

---

# Part II: Implementation Mechanisms

The following sections define concrete engine mechanisms required to implement Authority Projection. These are normative.

---

## 13. Authority Injection Mechanism

### 13.1 Authority Trait

A type is projectable as authority if it implements the `Authority` marker trait:

```rust
pub trait Authority: 'static {}
```

This trait is implemented by authority types (e.g., `TabularSubstrate`, `FilterPredicate`). It carries no methods; it exists for type discrimination.

---

### 13.2 Authority Registration

Widgets that own authorities declare this during tree construction via the `AuthorityProvider` trait:

```rust
pub trait AuthorityProvider {
    /// Return a type-erased reference to the authority this widget provides.
    /// Called by engine during tree traversal setup.
    fn provided_authority(&self) -> Option<(&dyn Any, TypeId)>;
}
```

The engine maintains a mapping from `(NodeId, TypeId)` to authority availability. This mapping is built once per tree mutation, not per frame.

**INV-AUTH-REGISTER-1:**
A widget providing authority MUST return the same `TypeId` for its lifetime.

**INV-AUTH-REGISTER-2:**
Only direct ownership is permitted. A widget cannot register authority it does not own.

---

### 13.3 Projection Type

The projection is a lifetime-bound, non-constructible wrapper:

```rust
pub struct Projection<'phase, A: Authority> {
    inner: &'phase A,
    // Private field with no public constructor
    _sealed: SealedMarker,
}

impl<'phase, A: Authority> Projection<'phase, A> {
    /// Engine-only constructor.
    pub(crate) fn new(inner: &'phase A) -> Self;

    /// Read access to the authority.
    pub fn get(&self) -> &A { self.inner }
}
```

The `'phase` lifetime is the context lifetime. When the context dies, the projection becomes invalid. Rust's borrow checker enforces this; no runtime checks needed.

**INV-AUTH-PROJECTION-1:**
`Projection` has no public constructor. Only the engine can create projections.

**INV-AUTH-PROJECTION-2:**
`Projection` does not implement `Clone`, `Copy`, or any lifetime-extending trait.

---

### 13.4 Context API

Each phase context exposes authority lookup:

```rust
impl<'a> LayoutContext<'a> {
    /// Request projection to nearest ancestor authority of type A.
    /// Returns None if no ancestor in the current subtree provides A.
    pub fn authority<A: Authority + 'static>(&self) -> Option<Projection<'a, A>>;
}

impl<'a> PaintContext<'a> {
    pub fn authority<A: Authority + 'static>(&self) -> Option<Projection<'a, A>>;
}

impl<'a> EventContext<'a> {
    pub fn authority<A: Authority + 'static>(&self) -> Option<Projection<'a, A>>;
}
```

The engine resolves the request by walking the ancestor chain from the current widget until it finds a widget providing the requested `TypeId`.

**INV-AUTH-LOOKUP-1:**
Authority lookup is O(depth). Depth is bounded by tree structure.

**INV-AUTH-LOOKUP-2:**
If multiple ancestors provide the same authority type, the nearest ancestor wins.

---

### 13.5 Failure Behavior

| Condition | Behavior |
|-----------|----------|
| No ancestor provides requested type | Returns `None` |
| Projection stored beyond phase | Compile error (lifetime) |
| Authority mutated during read phase | Impossible (no mutable access) |

No panics. No runtime guards. Rust's type system enforces phase bounds.

---

## 14. Intent Buffer Ownership & Flow

### 14.1 Engine-Owned Buffers

The engine owns all intent buffers:

```rust
// Inside engine frame state
intent_buffers: HashMap<TreeWidgetId, IntentBuffer>,

pub struct IntentBuffer {
    intents: Vec<Box<dyn Intent>>,
}
```

Buffers are keyed by the `TreeWidgetId` of the authority owner widget.

**INV-INTENT-BUFFER-1:**
Intent buffers are owned exclusively by the engine. Widgets never hold references to buffers.

---

### 14.2 Intent Trait

```rust
pub trait Intent: Any + Send {
    fn as_any(&self) -> &dyn Any;
}
```

Concrete intent types (e.g., `SelectRowIntent`, `ResizeColumnIntent`) implement this trait.

---

### 14.3 Emission API

Children emit intents via `EventContext`:

```rust
impl<'a> EventContext<'a> {
    /// Emit an intent to the nearest ancestor authority owner of type A.
    /// The intent is buffered; the owner processes it during deferred mutation.
    /// Returns false if no ancestor provides authority A.
    pub fn emit_intent<A: Authority, I: Intent>(&mut self, intent: I) -> bool;
}
```

The engine:

1. Looks up the nearest ancestor providing authority `A`.
2. Retrieves or creates the intent buffer for that ancestor's `TreeWidgetId`.
3. Pushes the intent into the buffer.

The child never touches the buffer directly. The engine mediates.

**INV-INTENT-EMIT-1:**
`emit_intent` may only be called during event handling phase.

**INV-INTENT-EMIT-2:**
The child has no visibility into the buffer contents or owner identity.

---

### 14.4 Owner Retrieval

Authority owners retrieve intents via a widget trait method called by the engine:

```rust
pub trait AuthorityOwner: Widget {
    /// Process pending intents. Called by engine during deferred mutation phase.
    /// The buffer is drained before this call; owner receives owned intents.
    fn process_intents(&mut self, intents: Vec<Box<dyn Intent>>);
}
```

The engine calls this method after event routing completes, passing the drained buffer contents.

**INV-INTENT-PROCESS-1:**
`process_intents` is called exactly once per frame if the buffer is non-empty.

**INV-INTENT-PROCESS-2:**
The buffer is cleared before the call. The owner receives owned data, not references.

---

### 14.5 Buffer Lifecycle

| Phase | Buffer State |
|-------|--------------|
| Frame start | Empty (cleared at previous frame end) |
| Event routing | Intents accumulate |
| Deferred mutation | Drained, passed to owner |
| Layout | Empty |
| Paint | Empty |
| Frame end | Empty |

---

## 15. Mutation Timing & Phase Timeline

### 15.1 Frame Phase Sequence

```
┌─────────────────────────────────────────────────────────────────┐
│                         FRAME N                                 │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  1. EVENT ROUTING                                               │
│     ├─ Input events dispatched to widgets                       │
│     ├─ Widgets read authority (immutable)                       │
│     ├─ Widgets emit intents → engine buffers                    │
│     └─ Event handlers return                                    │
│                                                                 │
│  2. DEFERRED MUTATION  ← NEW PHASE                              │
│     ├─ Engine drains intent buffers                             │
│     ├─ Engine calls owner.process_intents(intents)              │
│     ├─ Owner mutates authority state                            │
│     └─ Owner marks dirty flags (layout and/or paint)            │
│                                                                 │
│  3. LAYOUT (if dirty)                                           │
│     ├─ Top-down constraint propagation                          │
│     ├─ Widgets read authority (immutable)                       │
│     └─ Rects assigned                                           │
│                                                                 │
│  4. POST-LAYOUT SYNC                                            │
│     ├─ sync_scroll called on virtualizing widgets               │
│     └─ Realized ranges updated                                  │
│                                                                 │
│  5. PAINT                                                       │
│     ├─ Widgets read authority (immutable)                       │
│     └─ Primitives emitted                                       │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

---

### 15.2 Geometry-Changing Intents

If an intent causes geometry change (e.g., column resize):

1. Owner processes intent in deferred mutation phase.
2. Owner updates authority state.
3. Owner calls `cx.invalidate_layout()`.
4. Layout phase runs in the SAME frame.
5. All children receive updated geometry during their layout.

**INV-MUTATION-TIMING-1:**
Geometry-changing mutations take effect in the same frame, not the next frame.

**INV-MUTATION-TIMING-2:**
Layout always runs after deferred mutation if dirty.

---

### 15.3 Visual-Only Intents

If an intent causes visual change only (e.g., selection change):

1. Owner processes intent in deferred mutation phase.
2. Owner updates authority state.
3. Owner calls `cx.invalidate_paint()`.
4. Layout is skipped (not dirty).
5. Paint runs; children read updated state.

---

## 16. Relationship to sync_scroll

### 16.1 sync_scroll Is Not Authority Projection

`sync_scroll` is a pre-existing, engine-orchestrated synchronization mechanism for scroll offset propagation. It is NOT an authority projection mechanism.

| Property | Authority Projection | sync_scroll |
|----------|---------------------|-------------|
| Direction | Child reads parent | Engine pushes to child |
| Timing | On-demand during phase | Dedicated post-layout pass |
| Data | Arbitrary authority types | Single f32 (scroll_y) |
| Initiation | Child requests | Engine initiates |
| Mutation | Via intent queue | Direct method call |

---

### 16.2 Why sync_scroll Does Not Violate RFC-190

sync_scroll is lawful because:

1. **Engine-orchestrated**: The child does not choose when sync_scroll is called. The engine calls it.

2. **Unidirectional**: Data flows from ScrollArea → child. The child does not write back to ScrollArea.

3. **Narrow scope**: sync_scroll propagates exactly one value (scroll_y) for exactly one purpose (virtualization range update).

4. **Post-layout timing**: It runs after layout, before paint, in a dedicated engine pass.

5. **Not semantic authority**: Scroll offset is a viewport coordinate, not semantic state like selection or column geometry.

**INV-SYNC-SCROLL-1:**
sync_scroll remains as a parallel, engine-owned channel for scroll offset propagation.

**INV-SYNC-SCROLL-2:**
sync_scroll is not used for authority state. Authority uses the projection mechanism.

---

### 16.3 Coexistence

A composite widget like ListView uses BOTH mechanisms:

- **Authority Projection**: Header, body, footer read column geometry, selection, focus from TabularSubstrate.
- **sync_scroll**: Body receives scroll_y from ScrollArea for virtualization.

These mechanisms are orthogonal and do not conflict.

---

## 17. Rc/RefCell Prohibition Scope

### 17.1 What Is Forbidden

**FORBID-SHARED-SEMANTIC-AUTHORITY:**
Using `Rc`, `Arc`, `RefCell`, or `Mutex` to share semantic authority state between widgets.

Forbidden examples:

- `Rc<RefCell<SelectionState>>` passed to header and body
- `Arc<Mutex<ColumnGeometry>>` shared across children
- `Rc<TabularSubstrate>` held by multiple widgets

These patterns violate single ownership and enable uncoordinated mutation.

---

### 17.2 What Is Permitted

**PERMIT-MECHANICAL-LINKS:**
Engine-orchestrated, unidirectional, single-value coordination channels.

Permitted examples:

- `HorizontalScrollLink` (Rc<Cell<f32>>)
- `ScrollGroupId` for linked scrolling

These are permitted because:

1. **Single writer**: One widget writes, others read.
2. **Engine timing**: Updates occur at engine-defined points.
3. **Not semantic**: They carry mechanical coordinates, not domain state.
4. **Narrow**: Single scalar values, not complex state graphs.

---

### 17.3 HorizontalScrollLink Justification

`HorizontalScrollLink` is `Rc<Cell<f32>>`. Why is it legal?

| Criterion | HorizontalScrollLink | Forbidden Pattern |
|-----------|---------------------|-------------------|
| Writer count | 1 (ScrollArea only) | Multiple |
| Data type | f32 coordinate | Complex state |
| Semantic meaning | Viewport offset | Domain authority |
| Mutation timing | Engine-controlled | Arbitrary |

`HorizontalScrollLink` is a mechanical coordination primitive, not semantic authority. It does not require replacement.

**INV-MECHANICAL-LINK-1:**
Mechanical links are permitted only for single-writer, single-scalar, engine-timed coordination.

**INV-MECHANICAL-LINK-2:**
Mechanical links MUST NOT carry semantic authority (selection, focus, predicates, etc.).

---

## 18. Invalidation Granularity

### 18.1 Whole-Composite Invalidation

When authority changes, the owner marks itself dirty. The engine's standard dirty propagation marks descendants.

There is no fine-grained "only repaint the body" mechanism.

**INV-INVALIDATION-1:**
Authority change invalidates the owner. Descendants inherit dirty status via tree propagation.

---

### 18.2 Why Fine-Grained Invalidation Is Not Needed

1. **Authority changes are rare**: Most frames have no authority mutation.

2. **Paint is cheap**: Repainting header + body + footer is bounded by child count.

3. **Observer graphs are forbidden**: Fine-grained invalidation requires tracking which children depend on which authority fields. This is an observer graph.

4. **Simplicity**: Whole-composite invalidation is O(children) with no bookkeeping.

---

### 18.3 How Children Learn of Changes

Children do not receive notifications. They simply read authority during paint.

If authority changed → owner is dirty → children are dirty → children repaint → children read current state.

If authority did not change → children may or may not repaint → if they do, they read same state.

No subscriptions. No callbacks. No observer registration.

**INV-INVALIDATION-2:**
Children never self-invalidate based on authority changes. They read current state when painted.

---

## 19. Summary

RFC-HAL-190 introduces Authority Projection as a first-class architectural primitive.

It allows Halcyon to support arbitrarily complex composite widgets while preserving:

- a single widget tree,
- a single layout system,
- strict phase separation,
- and constitutional invariants.

With this RFC, no parallel UI architectures are required.

---

## 20. Implementation Checklist

For engine developers implementing this RFC:

1. Add `Authority` marker trait.
2. Add `AuthorityProvider` trait to Widget or as separate trait.
3. Add `Projection<'phase, A>` type with private constructor.
4. Add `authority<A>()` method to `LayoutContext`, `PaintContext`, `EventContext`.
5. Add `Intent` trait.
6. Add engine-owned `intent_buffers: HashMap<TreeWidgetId, IntentBuffer>`.
7. Add `emit_intent<A, I>()` method to `EventContext`.
8. Add `AuthorityOwner` trait with `process_intents()`.
9. Add deferred mutation phase between event routing and layout.
10. Verify `sync_scroll` continues to work unchanged.
11. Verify `HorizontalScrollLink` continues to work unchanged.
