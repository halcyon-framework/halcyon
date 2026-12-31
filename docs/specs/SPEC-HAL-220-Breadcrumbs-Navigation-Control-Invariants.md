# SPEC-HAL-220: Breadcrumbs Navigation Control Invariants

**Status:** Binding
**Layer:** Navigation Control
**Scope:** Breadcrumbs control only
**Ground Truth:** SPEC-HAL-201, SPEC-HAL-206, SPEC-HAL-207, SPEC-HAL-208, SPEC-HAL-216, SPEC-HAL-218, SPEC-HAL-228

---

## 0. Purpose

Breadcrumbs show one externally resolved path and offer explicit navigation to its preceding entries. The application supplies the meaning of that path. The control neither discovers hierarchy nor owns routing, history or content.

## 1. Conceptual Definition (Binding)

Breadcrumbs project the current resolved path supplied through NavigationHost. An application can supply a domain location by resolving a complete declared path under one host. It can also use an ordinary navigation sequence with no parent-child meaning. Both use the same presentation and selection mechanism. The complete ordered path remains distinct from chronological Back and Forward.

---

## 2. Authority Source (Binding)

Breadcrumbs are a **pure projection** of NavigationHost state (INV-228-D1).

- Path order is owned by NavigationHost — Breadcrumbs never compute or reorder it
- Current crumb identity is owned by NavigationHost — Breadcrumbs never infer it
- Breadcrumbs must never inspect widgets, focus trees, or internal state to derive path information

### Absent Authority Behavior (Binding)

When Breadcrumbs receive an **empty path** (no crumbs provided), they render **nothing**: zero visual output, zero layout footprint, zero hit regions.

This is the only allowed behavior. The following are **forbidden**:
- Rendering a placeholder, skeleton, or disabled state
- Displaying cached or last-known crumbs
- Inventing crumbs from widget state, route IDs, or any other source
- Falling back to locally stored path data
- Any "best effort" or "graceful degradation" rendering

Empty input → empty output. No exceptions.

---

## Invariant Class A — Ownership & Authority

### INV-A1: No Routing Authority

Breadcrumbs must not:
- perform navigation directly
- mutate application state
- manage history stacks

They emit **explicit navigation intents only**.

---

### INV-A2: Path Is External

Breadcrumbs do not own the path.

The application provides (via NavigationHost projection):
- the ordered list of crumbs
- which crumb is current

---

## Invariant Class B — Crumb Semantics

### INV-B1: Linear Ordered Path

Breadcrumbs represent a **strictly ordered sequence**.

No branching.
No graph semantics.

The host supplies the committed order. Any structural relationship is declared externally by the application before resolution.

---

### INV-B2: Exactly One Current Crumb

Exactly one crumb is marked as **current**.

The current crumb represents the active location.

---

### INV-B3: Preceding Crumbs Are Navigable

Crumbs **before** the current one:
- may be activated
- emit navigation intent for that crumb

Crumbs **after** the current one must not exist.

---

## Invariant Class C — Interaction Semantics

### INV-C1: Explicit Activation Only

Navigation occurs only via:
- pointer activation
- keyboard activation

No hover-triggered navigation.

---

### INV-C2: Current Crumb Is Non-Navigational by Default

By default:
- the current (last) crumb is **not clickable**
- activating it performs no action

This prevents accidental self-navigation.

---

### INV-C3: Optional Dropdown on Current Crumb (Explicit)

The **current crumb may optionally expose a DropdownMenu**.

If enabled:

- the dropdown is **explicitly configured**
- it lists **valid jump targets earlier in the path**
- selecting an item emits a navigation intent

The current-crumb menu is opt-in. The separate hidden-level menu follows section 3.

---

## Invariant Class D — Dropdown Integration (If Enabled)

### INV-D1: Dropdown Is a Separate Control

The dropdown attached to a crumb:
- follows SPEC-HAL-218 (DropdownMenu)
- follows SPEC-HAL-216 (PopupMenu semantics)

Breadcrumbs do not reimplement menu behavior.

---

### INV-D2: Declared Targets Only

The current-crumb dropdown reflects only explicitly supplied menu actions. The separate overflow dropdown may project exactly the currently hidden preceding entries under section 3. Neither menu infers destinations or adds a routing authority. Both follow INV-D1 and INV-D3.

---

### INV-D3: Dropdown Does Not Change Breadcrumb State

Opening or using the dropdown:
- does not mutate the breadcrumb path
- does not mark crumbs active/inactive

Only emitted intents may cause external updates.

---

## Invariant Class E — Visual & Layout Contract

### INV-E1: Crumbs Are Visual Labels

Each crumb consists of:
- a label
- an optional separator

No crumb is a container.

---

### INV-E2: Current Crumb Is Visually Distinct

The current crumb must be visually differentiated.

Visual distinction does not imply interactivity.

---

### INV-E3: Geometry Is Self-Contained

Breadcrumbs layout accounts only for:
- crumbs
- separators
- optional dropdown affordance

It does not depend on content size or routing depth.

---

## Invariant Class F — Disabled & Availability Semantics

### INV-F1: Disabled Breadcrumbs Are Absolute

When disabled:
- no crumb is activatable
- no dropdown may open

---

### INV-F2: Disabled Crumb Is Inert

A disabled crumb:
- emits no navigation intent
- opens no dropdown

---

## Invariant Class G — Binding & Integration

### INV-G1: Intent Emission Only

Breadcrumbs emit:
- explicit navigation intents (crumb index or key)

They do not:
- bind to models
- perform routing
- update state directly

---

### INV-G2: No Form Binding

Breadcrumbs must not integrate with FormBinder.

Navigation ≠ form input.

---

## Invariant Class H — Determinism & Safety

### INV-H1: Deterministic Interaction

Given the same path and inputs,
the same navigation intent is emitted.

---

### INV-H2: No Per-Frame Allocation

Idle and steady interaction must not allocate.

---

### INV-H3: Invariant Supremacy

No invariant may be violated for:
- UX convenience
- platform imitation
- feature parity

New behavior requires a new SPEC.

---

## 3. Location and constrained presentation (2026-12-31)

**Binding.** This section replaces the former ban on showing externally resolved domain paths. It does not introduce hierarchy discovery.

### 3.1 Location, history and Up

The application can request a complete declared location through one guarded NavigatePath. Every path starts with the same exact root NavigationEntry of its host. Equality includes parameters and the optional restoration key. Never reuse a node ID alone as a complete destination or conflate two different entries. The projection owner maps stable, distinct CrumbId values to exact entries and resolves an accepted crumb request to its supplied prefix. Revalidate against the current projection. Never concatenate locations or reconstruct one from focus.

For example, Plant › Alarm log can lead to Plant › Area › K-2102. From the compressor, HistoryBack returns to the journal. NavigateUp instead requests Plant › Area. After that commit, HistoryBack returns to the compressor. A denied, unavailable, retry or no-op outcome contributes no new location. Project the actual final committed state after any guard replacement. Separate hosts retain explicit contexts and independent histories.

### 3.2 Presentation on a finite offer

Layout measures the offered labels, separator, current typography and controls. Keep the complete path when it fits. Otherwise preserve current and as much context as fits, preferring root and immediate parent, then root and current, then current. Replace omitted preceding entries with one labelled ellipsis control in path order. Show it only when it represents at least one hidden entry. Short paths need no artificial collapse. Permit measured label shortening when needed, with readable complete identities available. At extreme widths prioritize a reachable overflow trigger where possible and keep every published region inside its allocation. Never split a text cluster or draw, focus or hit a clipped-away cell. Widening recomputes from the full supplied path. Empty input has zero footprint and no interaction.

One settled Layout result supplies painting, separators, primary hit regions, roving targets, menu anchor and hidden membership. Preserve roving identity where eligible. A newly hidden roving entry maps to overflow. Retire obsolete geometry and menu sessions when their source, anchor, availability or offer ceases to be valid. No mutation of path, focus or navigation from Paint or Layout.

### 3.3 Hidden entries

Explicit pointer or keyboard activation of the ellipsis opens the ordinary shared menu with each hidden preceding entry in order, preserving its full label, enabled state and exact identity. Opening, scrolling, moving focus, dismissal and reflow do not navigate. Choose only a still-offered, eligible hidden entry from that same session. Emit its original CrumbId once. Do not overload a caller ID as an overflow sentinel. The current-crumb menu remains independently configured and may coexist. Opening one menu cannot misroute a result to the other. Preserve the existing ordinary menu lifecycle, dismissal, focus and Capture rules under HAL-218, HAL-223 and HAL-328.

## 4. Non-goals

Routing, history storage, graph or taxonomy lookup, deep links, application data restoration and surface lifecycle belong to their existing owners.

## 5. Summary (Non-Normative)

One committed path can express a location. Back and Forward traverse the host's chronological history. Up requests a shorter path. Breadcrumbs only project and emit. Both menus use the same stock menu machinery and distinct target sets.
- Breadcrumbs are permanently **not hierarchy**

This SPEC locks Breadcrumbs as a **transparent navigation surface**, not a controller, and not a structural indicator.
