---
doc-id: halcyon-guide-input
class: first-class
authority: explanatory-non-binding
halcyon-revision: b3be05fcbd6bbb11d6750520991a1bacd3c1ccde
verified-at: 2026-07-24
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-009
  - SPEC-HAL-020
  - SPEC-HAL-024
  - SPEC-HAL-033
  - SPEC-HAL-176
  - SPEC-HAL-266A
  - SPEC-HAL-355
  - SPEC-HAL-356
  - SPEC-HAL-357
---

# Input, Events, Focus, and Actions

Revision `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`; two-axis tags per
SPEC-HAL-309 §7. Constitutional ground rules: no direct UI mutation from
callbacks, no interpretive intent resolution, deferred mutation only
[authority: binding — SPEC-HAL-002 §3.7, §3.11, §4.2].

Sections 1–5 and 7–8 retain that historical revision. Section 6 covers the
semantic Action System source update based on
`fe0808a0c692c8af21067ecb6a699da186126854`. Section 9 is a separately pinned
native-contact continuation.

## Who gets a click over a 3D viewport?

Use the native `0.292.0-beta` checkout at
`b6945ecbf40837cd08723d8a7588f087657851c2` with default features.

Run `cargo run --locked --example showcase` and choose **Viewport 3D**.
Keep **Fly camera** enabled. Under **Fly LMB target (local +Z)** choose
**Closed volume cube**. Drag with the primary button inside the
viewport, release, choose **Far unlit quad** and repeat.

The important observation is *which* figure rotates. This tool
manipulates the **selected target**. It does not choose the triangle
under the pointer on every move. Another tool could use the very same
image for picking.

### Separate routing from picking

1. **Find the UI recipient.** For a fresh press without capture,
   screen handling, modal coverage and the ordinary widget route
   determine which eligible target sees the event. An interactive
   control above the image can consume it. A drawn decoration alone
   supplies no input handler. Check the [event router](../../src/core/event_router.rs)
   before debugging the projection matrix.
2. **Choose the gesture.** The bare [`Viewport3D`](../../src/three_d/viewport.rs#L4470-L4480)
   reports `hit_testable() == false`. The [Showcase wrapper](../../examples/showcase/tab_viewport_3d.rs#L1107-L1141)
   accepts hits, focus, capture and scroll. It delegates layout and
   paint to the viewport and handles [target-phase input](../../examples/showcase/tab_viewport_3d.rs#L940-L1055).
   A navigation button can begin a camera operation. A primary press
   in Fly mode can begin a transform of the chosen figure.
3. **Keep the gesture coherent.** On successful start the wrapper
   requests pointer capture. Moves use local coordinates. Matching
   release ends the operation and releases capture. Blur and capture
   loss cancel the interaction. Crossing the viewport edge during a
   captured drag is different from starting a fresh press there.
4. **Query the world only when the tool needs it.** For example,
   perspective wheel zoom can anchor at a point under the cursor.
   The [wheel handler](../../examples/showcase/tab_viewport_3d.rs#L648-L678)
   checks the prepared target, committed view and matching model.
   It derives a ray and searches the declared triangles. Without a
   suitable anchor the demo can still apply unanchored zoom.

### Find a clipping error by hand

Use a logical rectangle with origin `(100, 50)` and size `400 × 300`.
Only its left half is visible. A pointer at `(250, 125)` passes the
visibility check. Subtract the origin and divide by the **full**
width and height. The normalized coordinates are `(0.375, 0.25)`.
Dividing by the clipped width would give `0.75` for X and point the
ray in a different direction. A fresh query at `(350, 125)` is outside
the visible half even though it lies inside the full rectangle.

The wrapper uses the global position for this calculation. Its drag
path already has a local position. Subtracting the origin twice is
an easy way to make picking work only at the top left of a window.
A logical ratio also needs no second display-scale multiplication.

### Check the failure path

~~~sh
cargo test --locked --features render-audit --example showcase tab_viewport_3d::tests
~~~

Look for `routed_figure_selector_click_binds_and_targets_the_named_fly_transform`
and `showcase_unavailable_presentation_cancels_wheel_and_anchor_before_any_later_sample`.
The first drives the selector and checks the affected transform.
The second prevents an old anchor from leaking into a later sample.
The audit feature also exercises the diagnostic labels described in
[Diagnosing a frame](diagnosing-a-frame.md).

This gesture policy belongs to the example. For a tool that actually
selects a shape under the pointer, follow the
[committed-frame query](shared-depth-viewport.md#query-the-frame-that-actually-prepared)
and its tests for failed preparation and resize. The numbered
reference below keeps its own earlier scope.

## 1. The Input Path, End to End

```text
OS events (winit)                    platform transport only
  -> InputFusion                     raw -> fused (SPEC-HAL-033)
  -> Screen::handle_input            modals top-first, then base screen
  -> widget-tree routing             EventRouter, phases, capture
  -> global shortcuts / actions      binding registry -> ActionId
  -> Screen::flush_pending_actions   same-frame sink polling
  -> Deferred Mutation Phase         intents to authority owners (SPEC-HAL-190)
```

Order evidence: trait doc on `Screen::handle_input` ("Called on modals
(top-first) and base screen before global shortcuts",
`src/core/app.rs:4785-4909`), `flush_pending_actions` ("after widget tree
routing, before build_scene", same trait), deferred mutation phase after
routing and before layout (`src/core/app.rs:1288-1300`, `:10734-10738`).

## 2. Input Fusion (SPEC-HAL-033)

`InputFusion` converts raw platform events into fused high-level events:
multi-click detection, drag recognition, scroll normalization, shortcut
matching [authority: draft-intent — SPEC-HAL-033:5 (`Status: Draft`) |
implementation: implemented — `src/core/input_fusion.rs:1-4`].
Live constants: double-click window 200 ms (SPEC-HAL-036 Phase 5), click
distance threshold 4 logical px
[implementation: implemented — `src/core/input_fusion.rs:21-22`, `:44-45`].
The fused vocabulary (`FusedInputEvent`, `KeyCode`, `Modifiers`,
`PointerButton`, `WheelDelta`, `ScrollSource`, `ShortcutId`,
`ShortcutScope`, `WindowId`, …) lives in `src/core/event/mod.rs`
(imports at `src/core/input_fusion.rs:7-11`). The production loop owns one
`InputFusion` instance [implementation: implemented —
`src/core/app.rs:9208`].

## 3. Widget Event Surface

`Widget::handle_event(cx, event, phase) -> bool` plus focus/capture/hover/
gesture/drag hooks [implementation: implemented —
`src/core/widget/mod.rs:2121`, `:2353-2372` (focus/capture enter/leave),
`:2515-2526` (hover), `:2550-2593` (gesture surface/commit/cancel),
`:2739-2765` (drag payload/accept/drop)]. Event phases and
tunnel/target/bubble routing are drafted in SPEC-HAL-009
[authority: draft-intent — SPEC-HAL-009:5 (`Status: Draft`)]. The live
`EventRouter` (`src/core/event_router.rs:70-118` fields; 76 members
inventoried 2026-07-24, `inspect EventRouter facets members` complete)
implements the pipeline concretely: phase-asserted entry
(`route_pointer_event` `:399`, `route_key_event` `:676`,
`route_input_event` `:3685`), capture-phase-then-target-and-bubble
dispatch (`dispatch_capture_phase_only` `:928`,
`dispatch_target_and_bubble` `:978`, `dispatch_to_widget` `:1089`),
gesture arbitration (`resolve_gesture_commits_for_pointer` `:1384`),
pointer-session cancellation (`:1624-1810`), focus/scope/escape/
directional navigation (`:2102-2986`), hover (`update_hover` `:3281`),
and drop-target resolution (`:3652`) [implementation: implemented].

Hit-testing is widget-tree-owned (`hit_test_grid`, `hit_test_nodes`,
`overlay_hit_regions` — `src/core/widget_tree.rs:213-218`); the compositor
is forbidden from hit-testing (INV-COMP-N11,
`src/compositor/mod.rs:25`).

## 4. Focus and Capture

- Per-domain focus state: `InteractionDomains` (SPEC-HAL-151) holds
  `focus_manager`, `pointer_capture_manager`, `keyboard_mode`, drag/drop
  session [implementation: implemented — `src/core/app.rs:11060-11067`].
- Focus recovery on rebuild: if the focused widget is destroyed, the router
  rebuilds the focus chain and re-focuses by chain index
  [implementation: implemented — `src/core/app.rs:10642-10666`].
- Focus scopes sync with the modal stack every frame; focus is forced back
  into the active scope [implementation: implemented —
  `src/core/app.rs:10682-10694`]; scope filtering is tree-assisted
  (`filter_focus_scopes`, `src/core/widget_tree.rs:933`;
  `is_focus_scope`/`defines_focus_scope`,
  `src/core/widget/mod.rs:2439`, `:2502`).
- Deferred focus from layout-mounted children (SPEC-HAL-260): applied
  after scene build, entering Capture only if the widget is
  `capture_eligible()` [implementation: implemented —
  `src/core/app.rs:11139-11162`].
- Modal shielding: `Screen::covers_point` decides pointer blocking;
  dismissal belongs to OverlayRoot via `Screen::dismiss_policy`
  (SPEC-HAL-127 Stage 4) — the modal must not dismiss itself
  [implementation: implemented — trait docs, `src/core/app.rs:4785-4909`].

## 5. Keyboard Authority Modes (SPEC-HAL-176)

Two live modes [authority: SPEC-HAL-176:3 (`Design / Binding`) |
implementation: implemented — `src/core/event/mod.rs:62-69`]:

- `Navigation` — "Keyboard events route through binding registry.
  hjkl/arrows for spatial nav, Tab for structural nav, Enter to
  activate/enter."
- `Capture` — "Focused widget owns all keyboard input. Only
  release_capture (Escape) is handled by the engine."

The mode is per-domain state feeding scene build and tooltip suppression
(`src/core/app.rs:11063`, `:11068-11073`).

## 6. The Action System (SPEC-HAL-020/A/B/C/D)

The adopted 2026-12-01 completion clauses govern definitions, resolution,
bindings and execution [authority: binding — SPEC-HAL-020/A/B/C/D].
Use an assigned `ActionId` and an `ActionKey<P>` for each discrete operation.
Use `ActionKey::unit` for `()` and declare a stable `ActionSchema` for other
parameter types. Supply owned typed arguments when creating the request.
The operation owner qualifies its subject and supplies the current
availability, mark and optional caption. Input authority still decides
whether a key reaches action resolution. [Implementation —
`src/runtime/actions/semantic.rs`, `src/core/app/semantic_actions.rs`.]

### Bind a Button to a typed operation

The Screen below owns the notification mode. It publishes only when the
mode changes. Its Button uses ordinary activation and receives the
operation's availability and mark. [Implementation —
`ScreenFrameContext::bind_action_button`, `AppContext::invalidate_actions`.]

```rust
use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::widget::Widget;
use halcyon::runtime::actions::{
    ActionClaim, ActionDefinition, ActionExposure, ActionFacts, ActionId, ActionKey,
    ActionMark, ActionOutcome, ActionRefusal, ActionRequest, ActionSchema, ActionSubject,
    ActionTarget,
};
use halcyon::widgets::button::Button;
use halcyon::widgets::label::Label;

const SET_NOTIFICATIONS: ActionKey<bool> = ActionKey::parameterized(
    ActionId(10_001),
    ActionSchema { name: "example.notifications.enabled", version: 1 },
);
const ACTIONS: &[ActionDefinition] = &[SET_NOTIFICATIONS.definition(
    "example.set-notifications",
    "Set notifications",
    "Choose whether to receive notifications",
    "Notifications",
)];

struct NotificationsScreen {
    enabled: bool,
    placeholder: Label,
}

impl Screen for NotificationsScreen {
    fn action_definitions(&self) -> &[ActionDefinition] {
        ACTIONS
    }

    fn evaluate_action(
        &self,
        request: &ActionRequest,
        subject: Option<&ActionSubject>,
    ) -> ActionClaim {
        if request.id() != SET_NOTIFICATIONS.id() {
            return ActionClaim::Absent;
        }
        let Some(&next) = SET_NOTIFICATIONS.arguments(request) else {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        };
        let owner_subject = ActionSubject::unit();
        if subject.is_some_and(|subject| subject != &owner_subject) {
            return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        let facts = if self.enabled == next {
            ActionFacts::disabled(None)
        } else {
            ActionFacts::enabled()
        };
        let mark = if self.enabled { ActionMark::On } else { ActionMark::Off };
        ActionClaim::present(owner_subject, facts.with_mark(mark))
    }

    fn execute_action(
        &mut self,
        cx: &mut ScreenContext<'_>,
        request: &ActionRequest,
        _subject: &ActionSubject,
    ) -> ActionOutcome {
        let Some(&next) = SET_NOTIFICATIONS.arguments(request) else {
            return ActionOutcome::Rejected(ActionRefusal::InvalidRequest);
        };
        if self.enabled == next {
            return ActionOutcome::Rejected(ActionRefusal::Disabled(None));
        }
        self.enabled = next;
        cx.invalidate_actions();
        ActionOutcome::Handled
    }

    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let node = cx.tree.add_child(cx.parent_node, Box::new(Label::new("")), None, 0);
        let label = cx.tree.add_child(node, Box::new(Label::new("Mute notifications")), None, 0);
        cx.tree.replace_widget_only(node, Box::new(Button::new(label)));
        cx.bind_action_button(
            node,
            ActionExposure::new(SET_NOTIFICATIONS.request(false), ActionTarget::contextual()),
        ).expect("the mounted Button has no competing activation");
        &mut self.placeholder
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

fn main() {
    App::new(AppConfig::default()).run(NotificationsScreen {
        enabled: true,
        placeholder: Label::new(""),
    });
}
```

In this example, the Button supplies `false` explicitly. An ID-only
shortcut or palette exposure of a non-unit action needs a deterministic
`default_action_request` from its provider. A chooser or equivalent surface
that already holds a qualified subject can use `ActionTarget::explicit`
with that provider and subject. AppRoot checks the live scope and reevaluates
the request before the operation owner runs. For checked programmatic
invocation, use `AppRoot::invoke_action` or `invoke_action_in_domain` as
appropriate to the actual input domain. [Implementation —
`src/core/app.rs` (`Screen`), `src/core/app/semantic_actions.rs`.]

### Application-owned typed operations

Register an `AppAction<P>` in the same `ActionRegistry` when the state and
effect belong to `AppContext`. Its typed function pointers receive that
owner directly. They capture no mutable model or widget. For example,
this registration exposes a checked theme operation using the existing
application theme owner.

```rust
use halcyon::core::app::AppContext;
use halcyon::core::theme::Theme;
use halcyon::runtime::actions::{
    ActionClaim, ActionFacts, ActionId, ActionKey, ActionMark,
    ActionOutcome, ActionSchema, ActionSubject, AppAction,
};

fn register_theme(app: &mut AppContext) {
    const SET_DARK: ActionKey<bool> = ActionKey::parameterized(
        ActionId(10_002), ActionSchema { name: "example.theme.dark", version: 1 },
    );
    app.registry.register_app_action(AppAction {
        key: SET_DARK,
        definition: SET_DARK.definition("example.set-dark", "Set dark theme", "Choose the application theme", "View"),
        default: |app| Some(!app.theme.is_dark()),
        evaluate: |app, next, _| {
            let facts = if app.theme.is_dark() == *next {
                ActionFacts::disabled(None)
            } else {
                ActionFacts::enabled()
            };
            let mark = if app.theme.is_dark() { ActionMark::On } else { ActionMark::Off };
            ActionClaim::present(ActionSubject::unit(), facts.with_mark(mark))
        },
        execute: |app, next, _| {
            app.set_theme(if *next { Theme::dark() } else { Theme::light() });
            app.invalidate_app_actions();
            ActionOutcome::Handled
        },
    }).expect("one compatible application operation");
}
```

Enroll `SET_DARK.request(value)` using the contextual policy or
`ActionTarget::current_subject(app.app_action_provider())`. The checked
AppRoot route evaluates current facts and invokes the typed function at
the ordinary settlement boundary. Legacy contextless execution helpers
cannot execute this registration.

At a Screen/Overlay mutation cutoff use `ScreenContext::invalidate_actions`.
An external owner can retain its qualified provider ID and call
`AppContext::invalidate_action_provider`. A component uses its existing
`EventContext::invalidate_actions` or
`WidgetTree::invalidate_action_provider(node)` after publishing state.
These invalidate that owner's subscribed facts, including explicit
off-focus exposures. `AppContext::invalidate_actions` remains a compatibility
convenience for the active owner, or all enrolled facts outside settlement.
Equivalent qualified requests share the publication across presentations.
Local presentation gates retain their own activation lifetime.

### Shortcuts and collection access

- Read an existing legacy action with `legacy_action(id)` and inspect a
  semantic definition with `definition(id)`. Use `all()` and the existing
  scope/search methods for legacy enumeration, or `definitions()` for
  the ordered definition index. Replace direct writes to `actions` or
  `list` with registration. Existing `Action { ... }` literals and
  `ActionRegistry::add` remain available for legacy registrations.
- Replace `shortcut_map` reads with `find_action_by_shortcut` or
  `BindingRegistry::lookup_binding`. Authored non-Hard overrides use
  `ConfiguredBinding` and `BindingConfiguration`. For application settings,
  `ActionRegistry::load_binding_configuration` checks the version, entries
  and registered IDs before replacing the authored layer entries.
  `BindingTarget::Remove` masks the exact pattern under the normal
  priority and layer rules. `configuration_json` exports authored settings.
  `effective_bindings` lists the resulting live bindings in display order.
  Existing `Action::shortcut` supplies its registration-time default.
- The legacy direct `execute` and `try_execute_shortcut` helpers invoke
  only legacy Global unit operations with an application handler. Keep
  managed and context-qualified requests on AppRoot's checked path.
  Ordinary unbound controls keep their existing callbacks.
- Custom `MenuHost` implementations can keep ID-only
  `drain_activations` for legacy commands. To dispatch a managed row,
  capture the installed `MenuActivation` from `MenuModel::activation_for`
  and return it through `drain_qualified_activations`. Refresh that
  installed projection through the existing host sync. A retired item or
  an ID without its managed qualification has no execution authority.

[Implementation — `src/runtime/actions.rs`,
`src/runtime/binding_registry.rs`, `src/model/menu_model.rs`,
`src/platform/menu_host.rs`. For the ordinary app composition, see
`examples/showcase/menu.rs`.]

## 7. Intents — Deferred by Construction

Widget interactions that mutate an authority owner's state are expressed as
intents, buffered on the tree (`intent_buffers`,
`src/core/widget_tree.rs:245`, `:879-888`) and delivered once per frame in
the Deferred Mutation Phase (SPEC-HAL-190 §15.1: INV-INTENT-PROCESS-1/2,
best-effort on removed owners)
[implementation: implemented — `src/core/app.rs:1288-1300`, `:10738`].
Tabular widgets add their own typed intent queue on the substrate
(`pending_intents: Vec<TabularIntent>`, `on_intent` observer —
`src/widgets/tabular_view/mod.rs:436-439`; SPEC-HAL-177
`Implemented / Closed`, SPEC-HAL-177:3). Same-frame *action sink* polling
belongs in `Screen::flush_pending_actions`, not in per-event
`handle_input` — per-event code cannot see same-frame sink writes from
dispatch (trait doc, `src/core/app.rs:4785-4909`).

## 8. Recorded Divergences

- SPEC-HAL-009 remains Draft. The header-attribution finding was resolved
  on 2026-11-23 under HAL-309's maintainer-authorship rule; that editorial
  correction does not adopt the draft's behavioral requirements.
- SPEC-HAL-033 is Draft while the fusion engine is live (§2):
  draft-intent + implemented.
- Gesture-driven redraw escalation is real (`Stage 42I` per
  SPEC-HAL-030:18) — cadence effects of input are covered in
  `runtime-and-frame-lifecycle.md` §3.

## 9. Native Contacts and Button Activation

Verified 2026-10-21 against code revision
`15040b309cbcb425f970e3e440e88c08362bbdfd` (`0.221.0-beta`).
The scoped contracts are binding HAL-112 §3 and HAL-128 §2.1; Draft HAL-033
and HAL-079 are not promoted by this implementation.

The platform adapter transports all four native contact phases, preserving
the native ID and normalizing coordinates once. InputFusion assigns checked
nonzero logical pointer IDs per contact lifetime and retains the original
qualified press and Touch type. Native ID zero cannot alias Mouse; focus loss
cancels contacts before its focus terminal
[implementation: implemented — `src/platform/window.rs:422`,
`src/core/input_fusion.rs:995`, `src/core/event/mod.rs:2891`].

Touch Down/Move/Up use the existing four-phase pointer route. Capture, release
and commitment use the actual pointer ID; the old single-pointer capture
mirror remains Mouse-only. `Widget::accepts_touch_pointer_input` is a static
opt-in, default false and true for Button. An inside press arms Button, first
exit disarms it, and only the initiating contact's inside release can activate
it. Touch does not implicitly move keyboard focus or manufacture hover
[implementation: implemented — `src/core/event_router.rs:1568`,
`src/core/event_router.rs:5082`, `src/core/widget/mod.rs:3117`,
`src/widgets/button.rs:934`, `src/widgets/button.rs:1126`].

Contact cancellation bypasses Screen/modal consumption and reuses tree-aware
terminal teardown. Modal dismissal shields only the initiating contact's
remaining sequence. iOS suspension retires normalized, queued and deferred
touch input before render-target teardown
[implementation: implemented — `src/core/app.rs:2071`,
`src/core/app.rs:2163`, `src/core/app.rs:8158`, `src/core/app.rs:14462`].

The six public `touch_contact_` regressions in
`tests/gesture_cancellation_stage4.rs`, seven platform/Fusion inline tests and
three App boundary tests passed. These are synthetic path and lifecycle
proofs. A separate iOS consumer also built, installed and launched with a
Complete Metal frame receipt. The maintainer's subsequent manual Simulator
check recorded twelve Button Down events, twelve Up events and twelve
activation callbacks. The final activation at 09:43:15.654614 UTC was followed
by Complete realization of the updated counter, submitted and presented.
Long-press selection, double-tap recognition, pan/scroll and pinch recognition
remain absent from this scoped implementation; HAL-128's Touch+Select
restriction is unchanged.

## Current source: open a filter panel beside its button

Start with the complete [Filter Popover example](../../examples/filter_popover.rs).
It opens two date fields, a checkbox, and Apply and Cancel next to a
toolbar button. The toolbar can scroll and clip its own content. The open
panel is still part of the same window and its ordinary controls remain
usable above the list.

```sh
cargo run --locked --example filter_popover
```

Open Filters and check Include completed items. The list still shows the
15 open activities. Press Apply and it shows 30 matching rows, including
completed activities. Reopen, clear the checkbox and dismiss with Cancel,
Escape or an outside click. The applied list stays the same. An outside
click is consumed through its release, so it does not select a row under
the panel. Wheel input outside the panel does not scroll the list behind
it. You can scroll the toolbar before opening the panel.

The screen captures its ordinary Button's checked handle when mounting the
toolbar. The click callback records an action. In the attached base
`Screen::update`, the screen calls `open_popover(tree, &trigger, body)` from
`core::composition` with the live handle and an ordinary `Mount` recipe.
The output is the occurrence's `PopoverHandle` and the recipe's ordinary
output. In this example the latter is the retained `FormFieldFeedback`
for the end-date field. No window coordinates or z values go into the
application code.

The screen owns which dates and checkbox value are drafts. Only accepted
Apply changes the applied model and the matching rows. The occurrence
handle does not own those values or turn a dismissal into Apply. The
example keeps the list's ScrollArea and containing layout while replacing
its matching row batch when the actual set changes.

A returned occurrence starts `Pending`. It does not own input while
Halcyon measures and places it. The normal frame path opens it after its
first eligible focus can be assigned. Keep its handle if the screen needs
to observe `Open` or `Closed(reason)`, or to request close from the same
screen update. A fully clipped or retired anchor or a body that cannot
fit does not leave a live panel. A closed handle cannot close a later
occurrence. An eligible stock child keeps its own input contract. Escape
dismisses the eligible child before it dismisses the parent. The panel
does not introduce a modal input root or a focus trap.

**Availability.** This is an unreleased source API at
`85a01f940b9d6ec066a0295038fd06d2ceccfe19` under
[HAL-415 section 7](../specs/SPEC-HAL-415-Anchored-Popover-Composition.md#7-adopted-first-native-profile--2026-12-09).
The first profile admits one anchored body in the attached native primary
screen. It does not claim browser runtime, secondary-window anchors,
modal-contained Popovers or nested generic Popovers. The example compiled
in a separate application against the public library dependency. The
macOS window workflow was exercised with controlled OS input, and native
placement, focus, stock selection, input lifetime and Metal readback have
separate owner tests. This is not a claim about the published
`0.274.0-beta` package.
