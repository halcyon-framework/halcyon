# SPEC-HAL-223: MenuSurface Contract Invariants

**Status:** Binding  
**Layer:** Surface / Interaction Contract  
**Scope:** MenuSurface only  
**Ground Truth:** SPEC-HAL-201, SPEC-HAL-206, SPEC-HAL-207, SPEC-HAL-222

---

## 0. Purpose

This SPEC defines **engine-grade contract invariants** for MenuSurface.

MenuSurface is the **structural and behavioral host** for menu presentation.
It is the only entity allowed to:
- host MenuItems
- manage menu layout
- manage menu lifetime and dismissal
- coordinate pointer / keyboard routing inside menus

This SPEC exists to prevent:
- MenuItem-driven behavior
- widget-level menu logic
- duplicated popup / context / dropdown mechanics

MenuSurface is the **single authority** for menus.

---

## 1. Conceptual Definition

A **MenuSurface** is a transient UI surface that:
- presents a list (or grid) of MenuItems
- optionally hosts separators and headers
- captures input while active
- resolves activation and dismissal rules

MenuSurface is **not**:
- an application controller
- a data source
- a navigation engine

It is an **interaction boundary**.

---

## Invariant Class A — Authority & Ownership

### INV-A1: Exclusive Menu Ownership

MenuSurface owns:
- MenuItem layout
- hit testing
- focus routing
- keyboard navigation
- dismissal rules

No child widget may override these.

---

### INV-A2: No Application Authority

MenuSurface must not:
- mutate application state
- interpret menu meaning
- decide what an action does

It coordinates interaction only.

---

## Invariant Class B — Composition Rules

### INV-B1: Allowed Children Only

MenuSurface may contain only:
- MenuItem
- MenuSeparator (SPEC-HAL-224)
- MenuHeader (SPEC-HAL-225)

No arbitrary widgets.

---

### INV-B2: Flat Structural Model

MenuSurface layout is **structural, not semantic**.

- No implicit hierarchy
- No recursive layout rules

Submenus are separate MenuSurfaces.

---

## Invariant Class C — Input Capture & Routing

### INV-C1: Exclusive Input Capture

While active, MenuSurface captures:
- pointer events
- keyboard events

Events do not leak to underlying UI.

---

### INV-C2: Deterministic Routing

Input routing inside MenuSurface is deterministic:
- hover → highlight
- activation → MenuItem intent emission
- outside click → dismissal

No ambiguity.

---

### INV-C3: Explicit Dismissal Rules

MenuSurface dismisses only on:
- outside pointer activation
- explicit cancel (Escape)
- successful MenuItem activation (if configured)

Dismissal policy is explicit.

---

## Invariant Class D — Keyboard Semantics

### INV-D1: Menu-Scoped Navigation

Keyboard navigation is scoped to MenuSurface:
- Arrow keys move highlight
- Enter / Space activates highlighted item
- Escape dismisses

No global shortcuts.

---

### INV-D2: No Implicit Focus Transfer

MenuSurface must not:
- steal focus permanently
- reassign focus on close implicitly

Focus restoration is explicit.

---

## Invariant Class E — Submenu Coordination

### INV-E1: Submenus Are Separate Surfaces

A submenu is:
- a new MenuSurface
- anchored to a MenuItem
- managed by MenuSurface orchestration

MenuItem never opens submenus itself.

---

### INV-E2: Single Active Path

At any time:
- one root MenuSurface
- one active submenu chain

No parallel open branches.

---

## Invariant Class F — Layout & Geometry

### INV-F1: Geometry Ownership

MenuSurface owns:
- menu width
- row height
- padding
- alignment

MenuItem does not influence geometry.

---

### INV-F2: Screen Boundary Responsibility

MenuSurface is responsible for:
- clamping to screen bounds
- flipping / repositioning if necessary

No child involvement.

---

## Invariant Class G — Animation & Time

### INV-G1: Animation Is Non-Semantic

Animation may affect:
- opacity
- transform
- appearance

It must not affect:
- routing
- timing of activation
- dismissal logic

---

### INV-G2: No Timers for Semantics

MenuSurface must not:
- delay activation
- infer hover intent via time

All semantics are event-driven.

---

## Invariant Class H — Determinism & Safety

### INV-H1: Deterministic Interaction

Given identical input sequences,
MenuSurface behavior is identical.

---

### INV-H2: Zero Allocation Steady State

No per-frame allocations during idle or hover.

---

### INV-H3: Invariant Supremacy

No invariant may be violated for:
- platform imitation
- perceived UX norms
- convenience

Extensions require a new SPEC.

---

## 2. Non-Goals (Explicit)

This SPEC does **not** define:
- visual styling
- animation curves
- menu item semantics
- command routing
- application shortcuts

Those belong elsewhere.

---

## 3. Summary (Non-Normative)

- MenuSurface is the **sole menu authority**
- MenuItems are inert action rows
- Submenus are surfaces, not children
- Input capture is absolute and deterministic

This SPEC locks MenuSurface as a **strict interaction boundary**.

## 4. Shared cascading menu realization — scoped binding adoption, 2026-11-29

JC requests real submenu nesting rather than a flat command list with visually separated groups. Current MenuItem declarations already contain submenu data, but MenuSurface::activate_index/select_highlighted emit every enabled row id and MenuSurfaceOverlay ignores submenu. Implement the existing INV-E1/E2 in the shared MenuSurface model and MenuSurfaceOverlay owner in place. HAL-222's scoped clarification governs declarations. All hosts of the shared overlay retain their existing public APIs and flat behavior; no specialized TODO menu engine or arbitrary widget nesting.

One root menu session owns one ordered active chain of distinct logical surfaces, with each level's current declaration membership, highlighted row, and parent branch identity; the chain has no separately mounted widgets, additional keyboard Capture or independent modal stack. Root and branch declarations stay inert, stable MenuItemIds are validated within their exact current level/path, and leaf emission uses the existing single external sink. An enabled nonempty branch exposes a registered CHEVRON_RIGHT trailing affordance, opens its child on explicit hover or activation/navigation, emits nothing and preserves the root session. Hovering another branch replaces only the successor path; hovering a leaf in an ancestor retires its descendants; moving into an admitted descendant preserves the ancestors. No hover timer, inferred command, intent triangle, delayed semantic operation or parallel branches. Use actual qualified pointer hit regions deepest/topmost first. Pointer press/release requires the same live session, level and enabled leaf, same actual pointer, with first-exit disarm; cancel, stale replacement, disabled row or retired branch never emit. Successful enabled leaf selection dismisses the whole chain and emits exactly its original leaf id once after clearing transient state. Outside pointer dismissal remains silent and consumed, with no fallthrough. Preserve existing external sink delivery: capture teardown after successful selection must not clear the just-emitted action.

MenuSurface remains index/intent authority, MenuSurfaceOverlay remains geometry/projection owner. Prepare the current complete bounded chain geometry and hit projection from canonical current anchor, font metrics, items and viewport at the existing legal layout/finalized projection boundary before Paint; do not extend the existing paint-written event geometry caches into cascading behavior. Paint reads immutable completed projection and emits existing overlay primitives/sidecars only. Use existing theme menu row height/padding/surface/shadow, reserve trailing registered icon slot for branch affordances (independent of shortcut slot); anchor child to its actual parent row, normally adjacent on the right with aligned top, flip left when necessary and clamp vertically/horizontally to actual admitted window bounds. No fictitious huge backdrop or synthetic viewport, no parent-content clipping, unrelated modal-band promotion, new render target or OS windows. Use one ordinary root dismissal region and current chain hit regions, strict owner-local depth order under HAL-359 and PM-007: every child's full background/shadow/content paints above all overlapping parent content, matching reverse-depth input priority, with strict local Z for shadow, fill, highlight, border, text and icon. No reliance on equal-Z clip hash/pipeline or insertion order. Reuse one geometry projection for paint and hit-test; changes invalidate only the actual owner/required composition, no idle work or per-frame rebuild. Bound active chain by finite current declaration depth and checked geometry/order arithmetic, no accumulating old paths or allocations during unchanged hover/idle.

Within the root's admitted keyboard session, Up/Down navigate the active deepest level skipping disabled/separators; Right or Enter/Space on an enabled branch opens/focuses its child and highlights the first enabled row; Left retires the deepest child and restores its parent highlight, root Left is no-op; Enter/Space on enabled leaf activates exactly once; Escape retains HAL-328 §22's structural release, silently closes the complete root session. No second raw Escape handler or app shortcut. Focus loss, outside click, policy changes and removal retire the exact root and descendants. Existing flat host behavior and native menu projection remain unchanged; exercise shared cascading behavior in actual framework-owned menu surfaces, with TODO DropdownMenu as the required current product witness. HAL-218 remains action-only; no remembered sort field/direction inside MenuSurface.

TODO Sort root now displays exactly two navigation branches, "Sort by" and "Direction". Sort by children preserve Task, Priority, Due date, Completed; Direction children preserve Ascending, Descending. Reuse existing leaf identifiers, current availability, provider sort operations and semantics; no changed sorting model, extra commands, or branch emissions. Root branches are not independently executing commands. Test actual mounted nested pointer and keyboard interactions, sibling replacement, disabled branches/leaves, same leaf release, Escape, outside click, resize/edge flip, current modal owner, leaf callbacks exactly once, no stale hit or state and unchanged flat menus. Native and Safari actual current visual proof, within JC's current approved input route; native tool failure must remain explicit. Do not launch another parallel task or redo unrelated qualification.

## 5. Position-aware cascade disclosure and root legibility — 2026-11-29

JC's actual Sort screenshot shows a left-opening child with a right-facing trailing affordance and a strongly emphasized vertical selection stripe. Supersede §4's unconditional right disclosure and right-first overflow fallback only. Retain the same actual MenuSurface/Overlay session, geometry, input, depth order and lifecycle authorities. The existing geometry preparation resolves the prospective placement of each enabled nonempty immediate child, including unopened branches, against its actual current parent panel, row and window viewport. Use exactly the same deterministic placement calculation for the affordance and actual opened child. Prefer right if the natural child fits; otherwise left if it fits; otherwise choose the side with greater available horizontal extent (right on tie), and use the existing truthful bounded no-fit placement/clip. Use the actual child measured width under the current metrics, including icons/shortcuts/disclosure slots. Vertical placement remains row-aligned and bounded by the actual viewport. Do not independently infer side in Paint. An opened child consumes the same admitted parent-row placement; no arbitrary side change or root relocation merely because the child opens. The existing projection identity/revision governs resize/viewport/font/branch changes and retained invalidation. Measure immediate candidate children only for currently admitted levels, not the entire declaration tree on each pointer event; reuse equal geometry.

At a branch-bearing level reserve stable leading and trailing disclosure gutters (each existing IconSize::S plus 8 logical px), independent of ordinary leading icons and trailing keyboard hints. Include these in actual measurement before placement, preserving label/content alignment, registered icons and clipping. Leaf-only levels retain their existing geometry. A left-opening branch uses registered CHEVRON_LEFT in the leading disclosure gutter; a right-opening branch uses CHEVRON_RIGHT in the trailing gutter. The arrow and its slot both express the actual prepared expansion side, before and after opening. The row is still the single action/navigation hit region; no extra disclosure control, input owner, or separate hit target. Disabled/unavailable branches cannot open; their established unavailable presentation is retained. The existing logical keyboard Right=enter and Left=return, Enter/Space/Escape semantics, disabled skip, same-session press qualification and leaf-only action emission remain unchanged; do not invert keyboard semantics according to the visual side.

For actual DropdownMenu root only, preserve leading trigger-edge alignment and below-trigger placement when the root fits. When leading alignment would overflow, align the actual root's trailing edge with the actual trigger's trailing edge, then apply the existing viewport clamp. If the root cannot fit below but fits above, place it immediately above the actual trigger; if neither fits choose the larger available vertical extent (below on tie) and clamp. Other root hosts retain their existing point/anchor placement semantics. Never move the root just to make room for a child. The root and open child remain separate visually legible panels, with the existing shadows, border and strict local depth order.

For the shared framework MenuSurfaceOverlay only, remove the dedicated vertical selection_indicator stripe from highlighted/pressed rows; retain the existing full-row row_selected fill, text_selected foreground and all active-path/disabled distinctions, existing selected leaf CHECK icon, and independent actual trigger focus/open cue. Do not change ListView/TreeView, menu bar title, native OS menu projection, or other selection indicator policies. No extra decorative stripe or replacement selection control.

Prove actual root anchoring and both-side branch icon/geometry agreement before/after opening, sibling/deeper chain transitions, one-sided/no-fit viewport and resize, normal flat menus/shortcut/icon labels, no clipped text or overlap of slots, native/WASM actual current TODO Sort. Use actual prepared projection and rendered evidence, not icon name alone. Preserve all prior interaction and layering proofs.


## 6. Stable icon columns and third-level TODO witness — 2026-11-30

**Status: Adopted / Binding scoped correction under the maintainer's explicit
menu-alignment and additional nesting request.** Retain §§4–5 except for the
specific geometry and TODO declaration changes below.

For each admitted menu level, reserve the ordinary leading icon column for
every action row if any action row at that level declares an icon. Its width
is the existing icon extent (the menu font size) plus the existing 6 logical
pixel gap. Otherwise reserve zero. This column is independent of both
position-aware disclosure gutters and the trailing shortcut column. The
same level-wide column width participates in measurement, prepared geometry,
label origins and clipping, including prospective child measurement. A row
without an icon consumes the same reserved extent; an icon, including an
existing selected-leaf CHECK, occupies that leading column. CHECK is not a
disclosure arrow and does not change sides when a submenu opens left. No
additional public MenuItem state, hardcoded TODO padding or synthetic icon
on unchecked rows. Unchanged icon-free levels retain their natural geometry.
Existing side-aware disclosure, root placement, shortcuts, depth ordering
and input ownership remain binding.

For the canonical TODO example, retain the existing Sort by and Direction
branches and every original leaf ID and command. Append a third root
navigation branch, "Field and direction", whose children are the existing
four SortField captions, each a navigation branch with Ascending and
Descending leaves. The resulting third logical level invokes the existing
Sort(field, direction) operation directly; it introduces no new sorting
semantics or remembered menu state. Assign unique stable IDs disjoint from
the existing IDs, and mark the combined leaf only when both field and
direction match the captured confirmed sort facts. Navigation branches emit
no action. This supersedes §4's exactly-two-root-branches restriction only
for this requested TODO demonstration. Preserve the original one-step
field-only and direction-only commands.

Verify equal label origins for mixed icon/no-icon rows, adequate natural
width including the shared column for the widest unchecked label, unchanged
icon-free flat layout, independent shortcut/disclosure slots, correct
left/right placement, the actual third-level path with one leaf emission,
and actual native and WASM Sort open/selection/dismissal. Reproduce the
reported WASM Sort refusal through the real current capture, projection
and overlay route and correct the evidenced owner-local defect; do not
replace the input route or infer a platform-specific failure from the
report alone.

## Managed action mark and visibility projection — 2026-12-01

**Status: Adopted / Binding, scoped HAL-020 integration.**
The existing MenuSurface consumes the immutable effective projection
of an enrolled action under HAL-020A. Keep MenuItem's authored structure
and public variants unchanged; use derived presentation facts keyed by
the actual admitted row/session. No new mutable MenuItem state authority.

For each level containing a checkable managed action, reserve one
leading mark slot of the existing icon extent plus six logical pixels.
On paints CHECK, Mixed paints MINUS, Off leaves it empty. None leaves
the reserved slot empty. When no authored icons are present, this slot
uses the existing leading icon column; when authored icons are present,
the independent mark slot precedes that column. The same allocation
participates in existing measurement, geometry and clipping. Preserve
the icon, shortcut and disclosure semantics of ordinary unbound rows.
The mark is not a selection cursor, hit target or toggle owner.
Disabled uses its existing muted foreground for the truthful mark.

Hidden managed rows are absent from the effective projection, not
removed from authored identity. Use existing menu geometry and session
settlement when projection changes, retiring affected armed identities.
Do not retarget a cached row to another item after filtering. Preserve
cascading levels, actual dismissal/selection result and the current
owner-qualified continuation under HAL-020B. No new MenuItem variant,
selection policy or parallel popup path.

## Retained command lists — scoped binding adoption, 2026-12-30

**INV-223-MENU-LIST.** MenuList is a public retained command list independent of a trigger. It presents a flat MenuItem offer, including separators, disabled commands, icons and hint text. Accept unambiguous leaf IDs. Reject duplicate IDs, submenus and invalid leading, trailing or consecutive separators with a typed error before installing or replacing a declaration. An empty offer has no activations. It owns no current value. Only a qualified enabled leaf emits its original MenuItemId once to the owner's callback. Successful activation leaves the retained declaration mounted. A hint does not create a shortcut.

**INV-223-RETAINED-SURFACE.** This is an ordinary in-flow hosting policy for the common flat menu machinery. Share MenuSurface row identity, navigation, qualification and activation rules and MenuSurfaceOverlay measurement, row geometry and painting with popup roots. Factor existing operations as needed. Do not copy the machinery, run a synthetic popup session or reopen after activation. Popup-only window confinement, Capture, overlay publication, cascade, dismiss and outside-click rules apply only to transient hosts. Preserve existing MenuSurface::show, sink clearing, managed marks, submenus and dismissal. Use actual local bounds, ordinary clip and layer order, natural content measurement and ordinary ScrollArea containment. Never register overlay regions or capture outside input for a retained list.

**INV-223-RETAINED-INPUT.** One focus target owns the retained list. Use normal scoped key routing for Up and Down, skipping separators and disabled items, and Enter or Space on the actual highlighted enabled command. Qualify activation by original pointer, live offer and enabled leaf through release. First exit disarms. Loss, cancellation and replacement retire stale press state without execution. Hover, padding, decoration and inert rows never activate. Preserve structural cancellation. No global command handling or additional keyboard domain.

**REQ-223-MENU-LIST.** Exercise retained and popup presentations of the same flat declaration, with identical row measurement and rendering in equal offers in both palettes. Prove independent usage, keyboard and pointer qualification, replacement, cancellation, disabled content, separators and repeated use. Existing cascading hosts and managed command behavior remain intact.

## Dropdown root edge clearance (2026-12-31)

**Binding correction.** For an actual DropdownMenu root, preserve the current below/above decision, leading, trailing, clamp and no-fit rules. On the chosen side leave a preferred three logical pixel gap between the actual settled trigger and its popup. Reduce the gap to the nonnegative spare room after fitting the naturally measured root, capped at three. No gap where the full menu already cannot fit. Never change side, displace the trigger, clip a fitting row or reduce capacity solely to gain a gap. This replaces immediate contact for that root when there is spare room. Share the preferred clearance and spare-room calculation with the ordinary HAL-201 detached desktop menu. Preserve each host's existing direction, effective row, viewport, reveal and fallback rules. The preferred clearance is independent of the menu's internal vertical padding.

Apply the clearance once to the prepared origin before producing the actual rows, paths or child projections. Painting, overlay publication, clipping, cascade and all pointer, touch and keyboard qualification use that same final geometry. No compensating input or paint translation. Preserve the host's outside policy in the gap, which is not an item. Disarm stale geometry. Do not change other root hosts, retained lists, submenu or point anchoring, marks, selection, session lifetime or command behavior.

Verify full, partial and zero clearance, above and below, clamp, constrained no-fit, fractional viewport, resize and child agreement. At matching offers with sufficient room, real stock controls with retained lists placed three pixels below their triggers must keep panel and row origins and label baselines stable when replaced by their open popup and restored after dismissal. Compare actual displayed data and hints in both palettes and preserve real differences in row count, width, enabled state, selection, hover, cue and shadow.
