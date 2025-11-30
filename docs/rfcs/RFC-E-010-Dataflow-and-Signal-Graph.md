# **RFC-E-010 — Dataflow & Signal Graph (Deterministic Reactive Engine)**

**Author:** Halcyon Architect
**Version:** 1.0
**Status:** Final
**Depends On:**

* E-001 Components
* E-002 ViewContainers
* E-003 Shader Components
* E-005 Virtualized Chart Panels
* E-006 Dashboard Components
* E-007 Data-Driven GPU Primitives
* E-008 Composition Helpers
* E-009 Integrated Visualization Layer
* HAL-115 Unified Timing Clock

---

# **1. Purpose**

Define the **final missing piece** of Halcyon’s architecture:
a deterministic, pull/push hybrid **Dataflow & Signal Graph** that:

* feeds data into GPU primitives
* synchronizes panels and dashboards
* drives animations and transitions
* coordinates interactions
* ensures consistency across the entire UI
* prevents ad-hoc state mutations
* guarantees reproducible behavior at any frame

This RFC closes the E-series completely.

---

# **2. Why This Exists**

Everything built so far — charts, dashboards, primitives, visualization tree — needs **ordered, deterministic, consistent data propagation**.

Without E-010:

* chart panels receive inconsistent updates
* dashboards desync
* primitives flicker
* LOD decisions jitter
* overlays lag behind cursor
* transitions lose sync
* interactions race with rendering
* dashboard-wide behaviors depend on update order
* multi-source data breaks reproducibility

E-010 formalizes the **correct way** all these components consume and propagate data.

---

# **3. Core Concept: The Halcyon Dataflow Graph**

A **directed acyclic graph (DAG)** representing:

* data streams
* transforms
* computed indicators
* layout-affecting signals
* viewport sync
* animation clocks
* GPU buffer update triggers
* visualization node updates

Each node has:

```
id
inputs[]
outputs[]
compute()
value
version
```

The graph ensures:

* ordering
* no cycles
* defined invalidation sets
* dependency propagation
* versioning
* atomic updates

This is **not** FRP, **not** Elm-style signals, **not** React hooks.
This is deterministic engine-grade dataflow.

---

# **4. Signal Types**

### **4.1 State Signal**

A directly assigned value:

* current price
* selected asset
* panel layout parameters
* color theme

### **4.2 Stream Signal**

Append-only:

* tick stream
* trade feed
* orderbook deltas
* OHLC aggregation

### **4.3 Derived Signal**

Computed from other signals:

* EMA
* RSI
* VWAP
* aggregated volumes
* zoomed candle set
* LOD choice
* heatcell intensity

### **4.4 Visualization Signal**

Feeds VizTree:

* viewport transform
* cursor position
* crosshair coordinates
* primitive buffer ranges

### **4.5 Action Signal**

Triggers behavior:

* start animation
* trigger panel transition
* reset viewport
* highlight region

Each signal type respects deterministic update order.

---

# **5. Execution Model**

### **Step 1 — Input ingestion**

External data enters through well-defined sources:

* tick feed
* widget input events
* time clock
* system state changes

### **Step 2 — Graph invalidation**

Any changed input marks dependent nodes as "dirty".

### **Step 3 — Topological compute**

Graph walks in sorted order:

```
for node in topo_order:
    if node.dirty:
        node.value = node.compute(inputs)
        node.version += 1
```

No node can compute twice per frame.

### **Step 4 — Update Visualization Nodes**

Dataflow emits:

```
viznode.update(value)
```

### **Step 5 — Renderer runs**

VizTree → composition → GPU tasks.

This completes one deterministic frame.

---

# **6. Dataflow Layers**

### **6.1 Core Engine**

Computes all graph nodes in topological order.

### **6.2 Viewport Layer**

Handles:

* pan
* zoom
* time/price transforms
* sync groups

### **6.3 Visualization Layer Integration**

VizNodes subscribe to computed signals.

### **6.4 GPU Update Layer**

Primitives receive:

* geometry ranges
* new buffer slices
* intensity changes
* updated indicator values

### **6.5 Dashboard Synchronization Layer**

One signal update can trigger:

* multi-panel crosshair moves
* sync group re-layout
* panel zoom alignment

### **6.6 Animation Layer**

Binding into HAL-115:

* time-based signals
* easing functions
* one-shot and continuous animations
* panel transitions

---

# **7. Dataflow Node Categories**

### **7.1 Source Nodes**

Emit new values:

* time tick
* user input
* data stream

### **7.2 Transform Nodes**

Compute derived values:

* candle LOD selection
* EMA calculation
* resize + zoom transforms
* bin aggregation

### **7.3 Gate Nodes**

Allow or block propagation:

* freeze viewport
* stop updates during transition
* throttle high-frequency data

### **7.4 Reactor Nodes**

React to condition:

* threshold triggers
* crossing events
* selection boundaries

### **7.5 Effect Nodes**

Cause side-effects outside graph:

* schedule animation
* update GPU buffer
* fire dashboard sync

Effect nodes operate after the graph stabilizes.

---

# **8. Subscription Model**

Every subscriber registers:

```
subscribe(signal_id, callback)
```

Callbacks invoke:

* GPU buffer updates
* VizNode updates
* layout recalculations
* dashboards re-sync
* overlays re-layout

Subscriptions must never trigger further graph recomputations during active compute.
They run **after** the graph step.

---

# **9. Performance Guarantees**

* O(N) per frame
* no node recomputes twice
* bounded memory
* predictable latency
* stable under high data volume
* full reproducibility
* zero dynamic allocation during execution
* zero locks during graph compute

Graph must handle:

* 50k+ edges
* 5k+ active signals
* 100–240 Hz update rate
* multiple dashboards
* multiple chart panels
* constant streaming data

---

# **10. Integration With VizTree (E-009)**

Dataflow updates:

* panel viewport
* primitive geometry ranges
* chart window slice
* indicator arrays
* heatmaps
* overlays
* crosshair
* selection regions

VizTree then:

* resolves transforms
* emits tasks
* renders frame

VizTree never computes indicator logic.
Dataflow never touches GPU resources directly.

---

# **11. Integration With Widgets**

Widgets feed dataflow through:

* user input
* configuration changes
* layout decisions
* selection operations
* toggles
* zoom commands

Widgets do not compute logic.
Dataflow decides what happens.

---

# **12. Deterministic Frame Timeline**

```
1. ingest external inputs
2. invalidate graph nodes
3. compute dataflow DAG (topo order)
4. update VizTree nodes
5. compose render tasks
6. batch tasks
7. submit to GPU
8. present frame
```

This is the law for every frame.

---

# **13. Constraints**

1. No cycles.
2. No synchronous feedback while computing graph.
3. No hidden side effects in compute().
4. No node may read GPU state.
5. No node may mutate widget state.
6. No compute based on wall-clock outside HAL-115 clock.
7. No implicit invalidation — all must be explicit.
8. No per-frame allocations.
9. No global mutable singletons.
10. Graph must stabilize before rendering.

---

# **14. Implementation Roadmap**

### **Phase 1 — Core Graph**

* graph structure
* topo sort
* invalidation engine
* node registry

### **Phase 2 — Widget Bindings**

* user input → signals
* layout signals
* viewport commands

### **Phase 3 — Dashboard & Chart Integration**

* viewport state
* sync groups
* derived indicator signals

### **Phase 4 — GPU Primitive Binding**

* primitive buffer updates
* LOD logic
* partial redraw

### **Phase 5 — VizTree Integration**

* VizNode update callbacks
* final deterministic ordering

### **Phase 6 — Animations**

* integrate HAL-115 timing
* transitions as signals
* easing bindings

### **Phase 7 — Final Stabilization**

* stress tests
* multi-dashboard tests
* high-frequency data tests
* reproducibility tests
