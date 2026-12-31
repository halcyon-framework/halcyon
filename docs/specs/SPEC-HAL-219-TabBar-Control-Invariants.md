# SPEC-HAL-219: TabBar Control Invariants

**Status:** Binding  
**Layer:** Control / Navigation Surface  
**Scope:** TabBar control only  
**Ground Truth:** SPEC-HAL-201, SPEC-HAL-206, SPEC-HAL-207, SPEC-HAL-208

---

## 0. Purpose

This SPEC defines **engine-grade invariants** for the TabBar control.

A TabBar is a **navigation selector** between mutually exclusive views.
It is not a container, not a layout manager, and not a content owner.

This SPEC exists to prevent TabBars from turning into:
- layout controllers
- content switches with hidden logic
- stateful view managers

TabBar **selects**, it does not **own**.

---

## 1. Conceptual Definition

A **TabBar** is a control that:

- presents a set of labeled tabs
- allows exactly one tab to be active at a time
- emits an explicit **tab selection intent**
- does not manage the content associated with tabs

TabBar **does not render or control tab content**.

---

## Invariant Class A — Ownership & Authority

### INV-A1: No Content Ownership

TabBar does not:
- own views
- mount widgets
- show or hide content

Content switching is handled externally.

---

### INV-A2: No Layout Authority

TabBar does not:
- position content
- reserve content space
- perform transitions

It occupies **only its own geometry**.

---

## Invariant Class B — Selection Semantics

### INV-B1: Single Active Tab

At most **one tab** is active at any time.

No multi-selection.
No partial activation.

---

### INV-B2: Explicit Selection Emission

Selecting a tab emits:
- a single, explicit selection intent
- identifying the selected tab

No implicit re-selection.
No auto-advance.

---

### INV-B3: No Selection Memory

TabBar must not:
- remember previous selections
- restore last state automatically
- synchronize selection internally

Selection persistence is application-owned.

---

## Invariant Class C — Input & Interaction

### INV-C1: Explicit Activation

Tab selection occurs only via:
- pointer activation
- keyboard activation

No hover-based switching.

---

### INV-C2: Keyboard Parity

Keyboard navigation must mirror pointer behavior:
- navigate tabs
- activate selection

---

### INV-C3: Re-Selecting Active Tab Is No-Op

Activating the already active tab:
- emits no event
- performs no action

---

## Invariant Class D — Visual & Layout Contract

### INV-D1: Tabs Are Visual Labels

Each tab consists of:
- a label (text or icon)
- an active/inactive visual state

Tabs are not buttons with side effects.

---

### INV-D2: Geometry Is Self-Contained

TabBar layout accounts only for:
- tabs
- internal spacing
- theme-defined padding

It does not depend on content size.

---

### INV-D3: Overflow Is Explicit

If tabs exceed available width:
- behavior must be explicit (scroll, wrap, clip)
- no implicit shrinking or hiding

---

## Invariant Class E — Disabled & Availability Semantics

### INV-E1: Disabled Tab Is Inert

Disabled tabs:
- cannot be activated
- emit no selection

---

### INV-E2: Disabled TabBar Is Absolute

When the TabBar is disabled:
- no selection changes
- no input handling

---

## Invariant Class F — Binding & Integration

### INV-F1: Selection Emission Only

TabBar emits selection intents only.

It must not:
- modify models directly
- perform routing
- bind values implicitly

---

### INV-F2: No Form Binding

TabBar must not integrate with FormBinder.

Navigation ≠ form input.

---

## Invariant Class G — Determinism & Safety

### INV-G1: Deterministic Selection

Given the same inputs,
the same tab is selected.

---

### INV-G2: No Per-Frame Allocation

Idle and steady interaction must not allocate.

---

### INV-G3: Invariant Supremacy

No invariant may be violated for:
- UX polish
- platform mimicry
- convenience

New behavior requires a new SPEC.

---

## 2. Non-Goals (Explicit)

This SPEC does **not** define:
- tab content rendering
- transitions or animations
- swipe navigation
- routing or history integration

Those belong to higher-level systems.

---

## 3. Summary (Non-Normative)

- TabBar selects **which view**, not **what to render**
- No content ownership, no layout authority
- Explicit, stateless selection emission

This SPEC locks TabBar as a **pure navigation selector**, nothing more.

## 4. Scoped tab-strip composition extension — 2026-12-12

**Status: Binding, additive adoption with HAL-420.** The complete contract
is in [HAL-420](SPEC-HAL-420-Tab-Strip-Composition.md), sections 1–5.
Its checked entries, both axes, passive metadata and identity-based roving
extend this selector without changing its selection-only output or
external active-selection owner.

The leaf wording in section 0 and INV-A1/A2/D2 is qualified only for the
admitted DocumentTabs topology: the placing composition mounts ordinary
Close Buttons as direct chrome children, and the TabBar lays out its
own cells and those control suffixes. The primary selection region
excludes each actual suffix, including a disabled Close. These children
are not document content. TabBar does not mount widgets, own documents,
decide Close, switch content or choose replacement selection.

The composed strip delegates its clip, offset and reveal to one ancestor
ScrollArea; the existing standalone overflow path remains. Preserve all
valid existing APIs and horizontal default presentation. HAL-420 defines
checked duplicate refusal and the nonreporting legacy-setter behavior.
No change to the meaning of INV-E1/F1/F2 or domain ownership follows.
Implementation and runtime qualification are separate from adoption.

## 5. Explicit document reorder role (2026-12-13)

Binding scoped amendment: HAL420 section 7 admits a separate typed intra-strip reorder intent for explicitly authored horizontal DocumentTabs only, qualifying INV-F1 and the selection-only wording solely in that role. The default TabBar remains selection-only. Document/order/content ownership, actual input routing, all other invariants and the existing retained composition remain unchanged.

HAL420 section 7.1 additionally admits a live passive lifted presentation and bounded paint-only neighbor motion for that same explicit document reorder role. It does not admit content transitions, a second Layout authority or changed default TabBar behavior. INV-G2 continues to prohibit per-Move or per-Paint allocation of duplicate tab/model/geometry collections; bounded gesture setup, existing animation handles and the ordinary retained-scene publication costs are not a second model or animation system.

## 6. Optional passive entry hints (2026-12-31)

**Binding, additive to HAL-420 sections 1–5.** A TabBar may explicitly opt into using the nonblank description of each offered TabEntry as its passive plain-text tooltip. The default is off. This leaves the entry shape, semantic description, dirty meaning, sizing, selection, roving, focus, input and overflow contracts unchanged. No inference from captions or application actions is permitted.

Use the actual visible primary region from the strip's existing Layout geometry with its current axis, offset and effective clip. Never include a Close suffix, fully clipped or retired cell, dead space or a reorder preview. Distinct entries on one strip retain distinct regions. A changed projection must not leave the previous declaration live. Publish only through the ordinary tooltip registration and window lifecycle. Do not mount per-tab overlays, dispatch input, acquire focus or introduce a timer. Reuse prepared metadata and retained publication. No per-frame rebuilding of tab collections or independent geometry cache is permitted.
