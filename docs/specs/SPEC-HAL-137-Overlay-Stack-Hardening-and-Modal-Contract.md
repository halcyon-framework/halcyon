# SPEC-HAL-137: Overlay Stack Hardening and Modal Contract

**Status:** Design / Binding
**Layer:** Engine coordination (event routing, focus, capture, overlay stacking)
**Scope:** Overlays: modal dialogs, popovers, menus, tooltips, transient panels
**Depends on:** SPEC-HAL-018, SPEC-HAL-122, SPEC-HAL-123, SPEC-HAL-127, SPEC-HAL-128
**Refined by:** SPEC-HAL-235 (central focus/restoration authority), SPEC-HAL-236 (domain overlay admission)
**Constrains:** Engine event pipeline, focus manager, overlay stack owner, widget event routing

---

## SECTION A — Problem Statement

Halcyon has overlays (menus, tooltips/popovers, dialogs) and already has contracts for overlay stack and capture (SPEC-HAL-127/128), but the overall overlay model must be **rock-solid and deterministic**:

* multi-overlay stacking must be explicit and stable
* modal input capture must be structural, not heuristic
* Escape/dismiss routing must be unambiguous
* focus transfer + restoration must be defined
* pointer capture interaction with overlays must be defined
* overlays must not trigger surprise work (layout/realization) outside the frame pipeline

This SPEC hardens the overlay system into a single engine-owned contract usable by higher-level systems (confirmation/validation pipeline, editors, wizards, etc.) without inventing bespoke ad-hoc behavior per widget.

---

## SECTION B — Design Principles

**PRINCIPLE-1: Engine owns overlays**
Widgets may request overlays. They do not coordinate overlays among themselves.

**PRINCIPLE-2: Determinism over convenience**
For any input event, it must be possible to answer “who receives it?” with zero ambiguity.

**PRINCIPLE-3: Modal means captured**
A modal overlay structurally captures all input (except explicitly whitelisted global shortcuts).

**PRINCIPLE-4: Non-modal means non-capturing**
Tooltips/popovers may block-hit-test locally but do not capture global input unless explicitly configured.

**PRINCIPLE-5: No surprise work**
Overlay open/close never triggers synchronous layout/realization/anchor resolution. It schedules state that is processed in the normal frame phases.

---

## SECTION C — Terminology

**Overlay**
A UI surface rendered above the base content, inserted into the overlay stack.

**Overlay Stack**
Engine-owned ordered set of overlays, topmost last.

**Overlay Kind**
One of: `Tooltip`, `Popover`, `Menu`, `Panel`, `Dialog`, `SystemModal`.

**Modal Overlay**
Overlay that captures keyboard and pointer routing globally.

**Dismiss Policy**
Rules for closing: Escape, click outside, selection commit, timeout, explicit close.

**Focus Trap**
Constraint that focus navigation must remain within the modal overlay subtree.

**Owner**
Logical source of overlay request (widget id / feature id).

---

## SECTION D — Overlay Classification and Capabilities

### D.1 Overlay kinds

**INV-OVL-KIND-1**
Every overlay instance declares an `OverlayKind`.

**INV-OVL-KIND-2**
`Tooltip` is always non-modal and non-focusable.

**INV-OVL-KIND-3**
`Menu` is non-modal but input-prioritized; it may consume pointer/keys while open.

**INV-OVL-KIND-4**
`Dialog` is modal and focusable.

### D.2 Capabilities flags

Each overlay declares:

* `is_modal: bool`
* `takes_focus_on_open: bool`
* `traps_focus: bool`
* `dismiss_on_escape: bool`
* `dismiss_on_click_outside: bool`
* `blocks_pointer_to_underlay: bool`

**INV-OVL-CAPS-1**
Capabilities are immutable for the lifetime of an overlay instance.

---

## SECTION E — Stacking and Lifetime

### E.1 Stack ordering

**INV-OVL-STACK-1**
Overlay stack order is strict total order; topmost overlay is the last element.

**INV-OVL-STACK-2**
Topmost modal overlay (if any) defines the **active modal boundary**.

**INV-OVL-STACK-3**
Non-modal overlays may exist above a modal overlay only if explicitly declared `allowed_above_modal=true` (default false).

### E.2 Overlay identity

**INV-OVL-ID-1**
Each overlay has a stable `OverlayId` for its lifetime.

**INV-OVL-ID-2**
Overlay open/close is performed only through the engine overlay coordinator by `OverlayId`.

### E.3 Lifetime semantics

**INV-OVL-LIFE-1**
An overlay is either `Opening`, `Open`, `Closing`, or `Closed`. No other states.

**FORBID-OVL-REENTRANT-CLOSE**
Closing an overlay must be idempotent; repeated close requests are ignored.

---

## SECTION F — Input Routing Contract

### F.1 Global routing priority

For each input event:

1. active pointer capture target (SPEC-HAL-128), if applicable
2. topmost modal overlay subtree, if present
3. topmost non-modal overlay that blocks pointer to underlay (hit-test gated)
4. base content tree

**INV-OVL-INPUT-1**
If a modal overlay exists, **no base content widget** may receive input events (keyboard or pointer), except whitelisted global shortcuts.

**INV-OVL-INPUT-2**
If pointer capture exists to a widget outside the active modal boundary, the capture must be cancelled immediately when the modal opens.

**INV-OVL-INPUT-3**
Non-modal overlays may consume pointer events only when hit-tested within their bounds (unless they explicitly capture pointer via SPEC-HAL-128 rules).

### F.2 Escape handling

**INV-OVL-ESC-1**
Escape is routed to the topmost overlay with `dismiss_on_escape=true`.

**INV-OVL-ESC-2**
If no overlay consumes Escape, it bubbles to base content (normal rules).

**FORBID-OVL-ESC-AMBIG**
Escape must never dismiss multiple overlays in one keypress.

### F.3 Click outside handling

**INV-OVL-OUTSIDE-1**
If `dismiss_on_click_outside=true`, a pointer-down outside the overlay bounds dismisses that overlay **only if it is topmost among overlays that request outside-dismiss**.

**INV-OVL-OUTSIDE-2**
Outside-dismiss must not leak the same pointer-down to base content in the same event cycle (no “click-through”).

---

## SECTION G — Focus Semantics

### G.1 Focus on open

**INV-OVL-FOCUS-OPEN-1**
If `takes_focus_on_open=true`, the engine assigns focus to the overlay’s initial focus target during the next focus phase (not synchronously in input handler).

**INV-OVL-FOCUS-OPEN-2**
If `takes_focus_on_open=false`, focus remains unchanged (but may become inactive if modal boundary forbids it).

### G.2 Focus trap (modal)

**INV-OVL-FOCUS-TRAP-1**
If `traps_focus=true`, focus navigation (Tab / Shift+Tab / arrow-based focus moves where applicable) must remain inside the overlay subtree.

**FORBID-OVL-FOCUS-LEAK**
No focus move may land on a widget outside the active modal boundary while the modal is open.

### G.3 Focus restore on close

**INV-OVL-FOCUS-RESTORE-1**
Engine stores `previous_focused_widget` on overlay open if it takes focus.

In a SPEC-HAL-235 focus domain this testimony is stored exactly once as
`FocusRestorationFrame::superseded_target` inside the authoritative per-domain
`FocusManager`. Overlay owners retain only opaque restoration tokens and must not
duplicate or reinterpret the previous target.

**INV-OVL-FOCUS-RESTORE-2**
On close, focus restores to `previous_focused_widget` if it remains registered,
eligible, and inside the surviving superseded focus domain; otherwise the central
resolver selects the deterministic lawful fallback (nearest ancestor when
available, or none). A fallback may not cross an exiting overlay-domain subtree.

---

## SECTION H — Pointer Capture Interaction

**INV-OVL-CAPTURE-1**
Pointer capture may only exist within the active modal boundary when a modal overlay is open.

**INV-OVL-CAPTURE-2**
If a non-modal overlay is opened, existing pointer capture remains valid unless the overlay explicitly requests capture cancellation.

**FORBID-OVL-CAPTURE-CROSS-MODAL**
Pointer capture across modal boundary is forbidden.

---

## SECTION I — Scheduling and Frame Phases

**INV-OVL-SCHED-1**
Overlay open/close requests are recorded as intents and applied in a dedicated engine phase before `layout_tree()`.

**INV-OVL-SCHED-2**
Applying overlay intents must not call layout, realization, or anchor resolution synchronously.

**INV-OVL-SCHED-3**
Dismiss actions arising from input (Escape/outside click) enqueue close intents; they do not mutate overlay stack immediately inside event routing.

---

## SECTION J — Minimal API Surface

Engine owns:

* `OverlayCoordinator`

    * `open_overlay(spec) -> OverlayId`
    * `close_overlay(OverlayId)`
    * `topmost_modal() -> Option<OverlayId>`
    * `route_input(event) -> RoutedTarget`

**FORBID-OVL-WIDGET-STACK**
Widgets must not maintain independent overlay stacks.

**FORBID-OVL-SHARED-MUT**
No overlay may mutate base widgets directly as a side effect of being opened/closed (only via explicit commands/events).

---

## SECTION K — Acceptance Criteria

SPEC-HAL-137 is satisfied when:

* [ ] Escape always dismisses exactly one overlay (topmost eligible)
* [ ] Outside click dismiss does not click-through
* [ ] Modal overlay prevents any base content input
* [ ] Focus trap works: focus cannot leave modal subtree
* [ ] Focus restore on close works deterministically
* [ ] Pointer capture cannot cross modal boundary
* [ ] Overlay open/close does not trigger synchronous layout/realization
* [ ] Tests exist covering: stacking order, modal boundary, escape routing, outside click, focus restore, capture cancellation

---

## SECTION L — Authoritative Statements

**AUTH-137-1: “Modal is structural capture, not convention.”**
**AUTH-137-2: “Dismiss is deterministic: one event, one target.”**
**AUTH-137-3: “Overlay lifecycle is scheduled, never synchronous surprise work.”**

## SECTION M — Shared modal presentation — 2026-12-05

**Status: Binding, additive presentation amendment.** This section governs the common Dialog appearance and the ordinary form-modal frame. Sections A-L and HAL-127/128/235/236 retain all input, dismissal, identity, scheduling and restoration authority. No new overlay runtime is introduced.

### M.1 Ownership and shared implementation

Dialog and ordinary form modals SHALL share one private implementation of card metrics, background, border, shadow and heading presentation. A private layout Widget may host an ordinary real child subtree through HAL-408 section 14. It owns layout and decoration only; it is not another modal stack, action owner, focus domain, pointer-capture owner or dismissal coordinator. Mounting a frame alone does not open a modal.

Dialog retains its configured button keys, results, default/cancel selection, dynamic-body update, handle and Screen lifecycle. Existing DialogConfig and DialogButton public field sets remain unchanged. Actual ordinary Button children own action input, appearance and framework focus under M.6; no virtual button paint/input owner remains. Appearance cannot infer a destructive role from a title, translated caption, button position or default/cancel flag.

### M.2 Additive explicit appearance

The existing Dialog exposes:

```rust
pub fn with_header_icon(self, icon: IconId) -> Self;
pub fn with_destructive_button(
    self,
    key: impl Into<String>,
) -> Result<Self, DialogAppearanceError>;
```

DialogAppearanceError implements Debug, PartialEq, Eq, Display and std::error::Error and has these exact variants:

```rust
pub enum DialogAppearanceError {
    UnknownButtonKey { key: String },
    AmbiguousButtonKey { key: String },
}
```

with_destructive_button requires exactly one existing configured button with that key, records presentation for that exact button, and changes no command/result or default/cancel semantics. Zero matches returns UnknownButtonKey; more than one returns AmbiguousButtonKey. Reapplying a role to the same button is idempotent. Multiple distinct explicitly marked buttons are admitted. A destructive cancel/default combination is not rejected or reinterpreted. Destructive-key metadata selects dialog-level destructive emphasis, including the leading icon tint. It does not override the ordinary Button appearance or select another surface. Default/cancel/action semantics remain unchanged. with_header_icon uses the ordinary registry and push_icon path; an unknown registered identity follows existing icon absence behavior and emits no empty decorative tile.

Add the built-in IconId::TRASH = IconId(24), named "trash", role Action, with a 24x24 viewbox and Stroke default mode. Author it through IconBuilder under HAL-265/265A. Existing IDs and definitions remain unchanged. This icon conveys appearance only and grants no delete action.

### M.3 Default visual recipe — compact owner correction, 2026-12-05

The maintainer rejected the initial oversized near-white card, large radii, icon badge and loose spacing. This section replaces the initial M.3 recipe. These are scoped modal defaults; global Theme, Panel, Button and other controls retain their existing defaults.

- The ordinary form frame has a maximum width of 360 logical pixels, a viewport margin of 16, normal inner padding 16 and outer radius 4. Width and padding clamp to the actual finite viewport.
- Dialog uses content-derived width rather than always consuming the maximum: measure the widest unwrapped body paragraph, the heading plus its optional icon/gap, and the complete natural footer row through the actual TextEngine. Desired width is the maximum of those content widths plus 32 and 280, capped at 360 and then by the viewport minus both margins. Wrapping happens at the resulting actual inner width. Footer rows may wrap as before. Empty text and absent icons contribute no fictitious width. Height follows actual heading/body/footer content; no fixed blank space, enlarged minimum height or filler.
- The opaque modal surface uses the current Theme surfaces.level2 as its base. Paint one rounded two-stop vertical GradientDef through the existing admitted push_gradient_rect path: top is base.lerp(surfaces.level3, 0.15), bottom is base, both opaque; stop offsets 0 and 1, normalized p0=(0,0), p1=(0,1). This is a restrained neutral surface, with no pure-white override, new palette, image imitation, backdrop blur or new renderer feature.
- Use current Theme shadow elevation[2], a one-physical-pixel outer border from borders.strong, and one inset physical-pixel hairline colored base.lerp(surfaces.level3, 0.5), opaque. Clamp the inset rectangle and radius for small bounds. The backdrop is black at alpha 0.30, bounded to the actual allocated viewport.
- Heading uses the current default font at default size + 3 and primary text color, without advanced styled-font requirements. The optional registry icon is 20 pixels, with a 10-pixel gap, in a heading row at least 24 pixels high. It is a bare leading icon: no colored square, pastel badge, tile background or reserved 40-pixel icon block. Its role tint remains accent for normal presentation and semantic.error for explicitly destructive Dialog. Unknown icon identity emits no tile or icon. There is no separate title band or title separator.
- Content follows the heading with 12 pixels of space. The Dialog footer follows body with 16 pixels of space. Preserve normal reading hierarchy and compact content-driven height.
- Action controls are actual ordinary Button widgets under M.6. Their geometry, padding, typography, radii, material, states and focus come from the current Theme's normal Button path. Footer layout may right-align and wrap actual Buttons with an eight-pixel gap; it supplies no alternate button skin or caption painter.
- At widths 320 and 390, actual TODO content must remain within its modal surface. The normal NewTask form uses available width up to 360; ordinary body layout remains its owner. No new scrolling or arbitrary long-document semantics are introduced.

All colors resolve from the current Theme at paint or the lawful retained appearance-publication boundary. Light/Dark changes update retained appearance. No private theme owner, animation or scheduler is introduced.

### M.4 Ordering and truthful focus

Decoration uses real supported rounded gradient, border, shadow and registry-icon primitives, with explicit strictly ordered local Z values under HAL-359. Equal-Z cross-pipeline order and a giant maximum-Z workaround are forbidden.

The shared form frame and Dialog root paint scrim at 0, shadow at 1, opaque rounded gradient surface at 2, outer border at 3, inset hairline at 4, optional bare registry icon at 5 and heading text at 6. The ordinary form frame's complete single body subtree is placed at Main anchor 16. Dialog paints body text at Main 7 and places its complete actual Button-child group at Main anchor 16. Both use the existing construction-time set_control_subtree_order contract. This preserves children's own local ordering, material and popup composition. No tree-order mutation occurs during layout or paint.

All action controls use real ordinary Button paint/material paths. There is no self-rendered overlay-range Dialog button substitute, manually appended parent focus cue or TextBackgroundSpan panel/button geometry. AppRoot modal bands remain the owner placing modal content above base content.

Exactly the current actual focused Button supplies its one coordinated focus projection from framework-owned facts through its ordinary appearance. The modal root does not mirror focused members or append another indicator. Pointer/keyboard capture and hover/press remain distinct facts. Default Cancel is established through the existing deferred-focus owner, and all activation follows the ordinary Button contract in M.6.

### M.5 Consumers and qualification

TODO confirm-delete explicitly selects TRASH and marks only its existing "delete" key destructive. Its existing default Cancel remains default. NewTask uses the shared form frame with PLUS and retains its real TextField, ComboBox, validation, typed FormBinder settlement, initial Name focus and real Cancel/Create Buttons.

Qualification includes existing Dialog keyboard, absolute-panel geometry and retained dynamic-body tests, checked appearance-key failure cases, actual narrow layout and strict paint ordering, consumed-frame output/lifetime/cleanup behavior, and real current-source native and headed Web TODO/Hosted observations in Light and Dark. Observe Delete Cancel/Confirm and keyboard default/focus, NewTask validation/Create/Cancel and its real Project popup, plus retained interaction continuity. A concept image or successful build alone is not visual qualification.

### M.6 Ordinary Button composition and shared UI style — 2026-12-05

**Status: Binding, replacement of the rejected modal-specific button recipe.** Modal action controls use actual tree-owned crate::widgets::button::Button instances and their normal current Theme path. The earlier ModalButtonTone/modal_button_appearance_values API and its separate Neutral/Primary/Destructive paint recipe are withdrawn from this uncommitted unit. Do not retain, publish or consume them.

#### M.6.1 Appearance and ownership

Cancel, Delete, Create and other configured actions inherit the same Button typography, natural geometry, padding, radii, material selection, hover/pressed/disabled treatment, animations and focus composition as ordinary buttons in the enclosing application. The TODO application's existing Theme ButtonMaterialPolicy::SdfV3 therefore applies to its modal Buttons. Do not assign a prepared modal style, explicit SDF override, custom caption treatment, flat red/primary surface, copied SDF image, detached Button painter or parallel skin. Existing Button material admission, availability and declared fallback remain its owners.

The form frame supplies only the compact modal surface/layout of M.3. NewTask retains its real ordinary Cancel/Create Buttons and existing callbacks, Name/Project binder, validation, initial Name focus and drafts. It does not own another button-style generation/republication loop.

Dialog installs one actual Button per configured DialogButton, in configuration order, as real direct children of its private layout root. Each ordinary on_click callback forwards that immutable configured index/key to the existing Dialog result owner. DialogConfig/DialogButton public field sets, DialogHandle, dismissal policy and Screen lifecycle stay compatible. The root owns the common card/heading/body layout and dynamic body producer; the Buttons own their ordinary input, appearance, capture and actual framework keyboard focus. No virtual focused-button index, manually painted button, duplicated button press/hover state or parent focus indicator survives.

Explicit destructive-key metadata remains checked under M.2, but only supplies dialog-level destructive emphasis such as the leading icon tint. It does not override an ordinary Button's surface or invent another role skin. Default/cancel flags retain their command and initial-focus meaning.

#### M.6.2 Construction, layout and order

Construct the private root and all actual Button children at the existing lawful Screen build/mount boundary, capture their concrete typed handles, wire the complete action set and install the complete child group through set_control_subtree_order(root, all_button_roots_in_config_order, Main { z_index: 16 }). This is one fresh closed construction, not a second tree, replacement during update, manual per-leaf Z or independently mounted painter.

Measure and place Buttons through their actual ordinary Widget layout. Arrange them right-aligned with an eight-pixel gap and wrap complete rows when necessary. Do not impose modal-specific Button padding, radius, caption offsets or appearance metrics; button caption sizing/overflow remains the ordinary Button contract. Dialog title/body wrapping and compact content-fit card width remain M.3's layout policy. NewTask likewise retains actual ordinary Button layout.

Both form frame and Dialog chrome use the M.4 main-range sequence. Dialog body text is at local Main 7; its complete action-child group is at Main 16. AppRoot's existing modal bands place this whole modal above base content. Real Button content, SDF images and own focus cues remain in their admitted child composition. Remove the old blanket self-rendered overlay hit-region/button-paint workaround. The engine modal boundary and existing dismissal policy still prevent base click-through. The existing actual panel-rect projection supplies outside dismissal.

#### M.6.3 Focus and navigation

Initial focus is requested through the existing deferred engine path for the first configured is_default Button, else first is_cancel, else first Button. No-button Dialog has no action focus target. The modal root remains a focus scope and is not an additional focusable action.

Actual Button/FocusManager facts are the only current focus authority. Tab/Shift-Tab use the existing modal focus chain. To preserve Dialog's existing cyclic logical arrow behavior, the Dialog construction owner may wire a private optional pair of typed previous/next Button handles on each action Button, only for this freshly installed closed action set. Left/Up requests the previous member and Right/Down the next member, in configuration order with wrap. With zero or one member no link is required. This is immutable membership metadata, not current focus state or another focus manager.

Ordinary public Button construction has no such links and retains its current navigation. A linked Button only handles its actually routed arrow key by resolving the qualified current neighbor and requesting the existing router focus redirect. It never writes FocusManager or framework facts. Add a private crate-only typed adapter to EventContext if necessary:

```rust
pub(crate) fn redirect_focus_to<W: Widget>(
    &mut self,
    target: &WidgetHandle<W>,
) -> bool;
```

The adapter uses the existing current event tree, HAL-407 checked resolution and existing redirect_focus operation. Unavailable/retired/wrong-tree target returns false without redirect, fallback retarget or panic. It stores no target/focus global. The configured Button consumes a failed member-navigation request while retaining current focus, so an obsolete link cannot escape its modal group. The construction owner verifies the complete same-parent member set before wiring. A one-member set need not link to itself. Do not expose a new public navigation/group API.

Enter/Space, key-repeat suppression, press/release timing, pointer first-exit cancellation, hover, capture, disabledness and activation are the ordinary Button contract under HAL-112/128/328. In particular, Button owns key-up activation and pointer capture; the old virtual Dialog implementation is not an alternative Button contract. Preserve valid click/keyboard operation, safe default Cancel, exactly-once result, modal trapping/restoration and no activation on invalid release. Do not recreate legacy press/re-entry shortcuts in a new custom handler.

#### M.6.4 Lifetime and qualification

A dynamic body update reflows the same root and the same Button mounts, preserving their actual focus/capture/action lifetimes. It does not rebuild or recapture successors. Genuine root replacement/removal uses existing engine retirement for all child handles, actions, capture and material resources. No detached clone/painter, local semantic focus mirror or manual callback replay is permitted.

Tests and real native/Web observation must establish actual Button mounts, current Theme SdfV3 publication/admission in TODO, matching ordinary/modal material treatment, valid pointer and keyboard activation, invalid release/first-exit cancellation, default Cancel, Tab and cyclic arrows, retained body-update identities/focus/capture, theme change on the same live controls, ordinary NewTask validation/Create/Cancel and no base input leak. Adapt old virtual-owner implementation assertions to real child-owner facts while preserving every externally meaningful scenario and safety assertion. Keep all earlier source-specific failed/successful records accurately attributed.

### M.7 Bounded inherited icon-validation coverage — 2026-12-05

HAL-265A retains its declared Proposed status. Section M.2 adopts its authored-geometry/validation discipline for the new TRASH definition; this modal amendment does not retroactively adopt or certify the complete existing icon set.

The inherited test named test_all_builtins_comply_with_visual_contract actually covers IDs 1 through 17. Preserve that existing test and its original coverage in this unit, and validate TRASH explicitly with the new modal_trash_has_stable_action_identity_and_valid_geometry owner test. The complete registry identity test still includes the new icon. Do not describe this bounded result as successful visual validation of all 24 built-ins.

The attempted broader check through TRASH exposed the unchanged MAIL (ID 19) layer-2 quarter-grid coordinates (19.5, 8.25), (12, 13.75), (4.5, 8.25). Preserve that actual failed result as an unresolved inherited icon finding. It is not caused or fixed by modal presentation. Existing icon definitions and validate_icon remain unchanged; no skip/ignore, allowlist, altered precision rule or passing relabel is authorized. A separate icon correction requires its own inspected scope and preservation/visual qualification.

### M.8 Stock Dark workspace dialogs — 2026-12-29

**Status: Adopted / Binding.** For stock Dark replace M.3's outer radius,
gradient, inset highlight, heading and footer decoration by the HAL-012
panel, a single strong border, square corners and the existing bounded
shadow. Keep the backdrop. Use a full-width band and one seam at the
heading, minimum height 30, horizontal padding 12 and stock title role.
Keep the registry icon, optional destructive emphasis and wrap. Use the
current measured heading on every sizing path. Fit to the finite available
width and preserve M.3's body margins, clamp and wrapping. In Dialog
use the stock action bar with one top seam, minimum height 40, horizontal
inset 12 and 8 between actions. Measure all real button rows, including
wrapped rows. Ordinary modal body composition retains its own children
and any authored footer. Preserve M.4 ordering using actual rectangular
primitives. Light retains the earlier frame and layout.

**INV-137-EXPLICIT-TONE.** The ordinary Dialog builder also exposes

~~~rust
pub fn with_button_tone(
    self,
    key: impl Into<String>,
    tone: ButtonTone,
) -> Result<Self, DialogAppearanceError>;
~~~

Validate a unique configured key as in M.2 using the same two errors.
The last valid explicit tone per key wins and installs the HAL-012
appearance on that key's actual ordinary Button at construction. This
qualifies M.6.1 for that explicit request only. No implicit destructive,
default, cancel or positional role. Do not revive the withdrawn modal
style. The old destructive key retains only its M.2 meaning. All config
fields, callbacks, action identity, focus, capture, input, dismissal
and restoration rules remain in force. Test checked keys, key-specific
replacement, unmarked siblings, retained body updates and actual activation
through the existing modal tests and a public consumer.

### M.9 Stock Light workspace dialogs (2026-12-29)

**Status: Adopted / Binding under HAL-012 INV-012-DESKTOP-PARITY.**
Apply §M.8 to stock Light with its own desktop palette. This supersedes
its previous frame and layout preservation. Explicit action tones and
the actual key, modal, dismissal and focus ownership stay in force.

### M.10 Ordinary inline frame presentation (2026-12-31)

**Status.** Adopted additive use of M.4 and M.8–M.9 for HAL-408 §33. An inline frame is ordinary content at its assigned location. It installs no modal, viewport dimming, outside dismissal, implicit action, default focus or focus loop. Share the actual opaque face, strong perimeter, measured stock heading, optional registry icon, band, seam and strict local chrome order with the ordinary modal frame. No duplicate chrome renderer. No effect on the existing modal or Dialog. Use the same theme-owned shadow only where admitted inside the parent clip. Never add a scrim to an inline face.

The frame follows its assigned finite width without the ordinary modal viewport margins or width cap. When unbounded in width use the ordinary default card width subject to the supplied minimum. Use the shared twelve-pixel desktop inset on both sides of the body and eight above and below it, reduced as necessary for a narrow or short allocation. The header begins at the top. Measure the optional actual trailing Button at its ordinary size, keep it inside the perimeter, vertically centered and separated from the title by an eight-pixel gap. Reserve its width before wrapping and clipping the heading. Increase header height for actual button or title metrics when necessary. Use the normal thirty-pixel minimum for a single stock line. Resolve the real body against the remaining width and height. In a bounded loose height request the measured height including header and insets. Respect a tight supplied height. All extents and clips remain finite and nonnegative. At insufficient extent reduce available insets and clip to disjoint actual content and heading regions, never overlap title, button and body or paint an interactive control outside its allocation. Child popups retain their own ordinary authority.

Verify parity with real modal chrome for shared roles, long and short titles, optional icon and action, very narrow and short allocations, title clipping, active action, fixed and natural heights, palette swaps, retained edits, unchanged real modal ordering, focus and closure.
