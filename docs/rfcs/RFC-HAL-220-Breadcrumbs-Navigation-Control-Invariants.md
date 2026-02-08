# RFC-HAL-220: Breadcrumbs Navigation Control Invariants

**Status:** Binding  
**Layer:** Navigation Control  
**Scope:** Breadcrumbs control only  
**Ground Truth:** RFC-HAL-201, RFC-HAL-206, RFC-HAL-207, RFC-HAL-208, RFC-HAL-216, RFC-HAL-218

---

## 0. Purpose

This RFC defines **engine-grade invariants** for the Breadcrumbs navigation control.

Breadcrumbs provide **contextual navigation visibility** and **explicit jump-back affordances**
within a linear or hierarchical navigation path.

This RFC exists to prevent Breadcrumbs from turning into:
- hidden routers
- stateful navigation controllers
- implicit history managers

Breadcrumbs **expose path**, they do not **own navigation**.

---

## 1. Conceptual Definition

A **Breadcrumbs** control represents an **ordered navigation path**:

```
Root / Section / Subsection / Current
```

It allows the user to:
- understand current position
- navigate explicitly to earlier points in the path

Breadcrumbs do **not** manage routing, history, or content.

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

The application provides:
- the ordered list of crumbs
- which crumb is current

---

## Invariant Class B — Crumb Semantics

### INV-B1: Linear Ordered Path

Breadcrumbs represent a **strictly ordered sequence**.

No branching.
No graph semantics.

---

### INV-B2: Exactly One Current Crumb

Exactly one crumb is marked as **current**.

The current crumb represents the active location.

---

### INV-B3: Past Crumbs Are Navigable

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

This behavior is **opt-in** and **never implicit**.

---

## Invariant Class D — Dropdown Integration (If Enabled)

### INV-D1: Dropdown Is a Separate Control

The dropdown attached to a crumb:
- follows RFC-HAL-218 (DropdownMenu)
- follows RFC-HAL-216 (PopupMenu semantics)

Breadcrumbs do not reimplement menu behavior.

---

### INV-D2: No Hidden Navigation Logic

The dropdown:
- does not infer destinations
- does not auto-populate
- reflects only explicitly provided targets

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

New behavior requires a new RFC.

---

## 2. Non-Goals (Explicit)

This RFC does **not** define:
- routing implementation
- history stacks
- breadcrumb auto-generation
- deep-linking or URLs

Those belong to higher-level navigation systems.

---

## 3. Summary (Non-Normative)

- Breadcrumbs expose **where you are**
- Navigation is **explicit and external**
- Optional dropdown on the current crumb is allowed — **only if declared**

This RFC locks Breadcrumbs as a **transparent navigation surface**, not a controller.
