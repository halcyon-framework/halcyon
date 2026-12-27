# SPEC-HAL-410: Application, Screen and Window Integration

- **Author:** JC
- **Date:** 2026-12-03
- **Status:** Binding - additive Screen construction, retained-update and integration contract. Implementation and runtime qualification are open.
- **Layer:** Existing App/Screen lifecycle and explicit composition boundaries.
- **Depends on:** HAL-002, HAL-002A, HAL-018's applicable adopted clauses, HAL-020, HAL-082A, HAL-151, HAL-154, HAL-161, HAL-162, HAL-163, HAL-207, HAL-354 and HAL-406 through HAL-409.
- **Extends:** HAL-018 for the narrowly identified Screen behavior below. No general adoption of its historical Draft.
- **Related work:** [Developer workflows (#9)](https://github.com/halcyon-framework/halcyon/issues/9) and [public API design (#10)](https://github.com/halcyon-framework/halcyon/issues/10).

## 1. Consumer problem and inspected baseline

A reusable component should fit a small Screen, a large nested workspace and
a dynamic application without acquiring application-wide or window authority.
The developer must also be able to distinguish construction, retained update,
navigation activation, mount retirement and native-window lifetime.

Source observations refer to revision
e4946489b1777f672d83b12324fd01ad9d46a47b.

| Source | Observed behavior |
| --- | --- |
| [app.rs](../../src/core/app.rs), Screen::build | Required legacy method returns a mutable Widget reference tied to the Screen/context lifetime. |
| [app_root.rs](../../src/core/app/app_root.rs), rebuild_active_view | Both base and modal calls discard that reference; the real mounted root is found by the exact child insertion delta. |
| [hello_world.rs](../../examples/hello_world.rs) | Stores a placeholder Label to satisfy the legacy return shape while actual mounted widgets belong to the tree. |
| app_root.rs, rebuild_active_view | Calls update for the active base Screen even without a rebuild; the modal loop has no corresponding update call. |
| app_root.rs, push_screen/pop_screen/open_modal/close_modal | Activation callbacks, stack lifetime and deferred mounted-root teardown are distinct operations. |
| app_root.rs, flush_screen_action_reducers | Existing action settlement processes the top modal and the active base; it does not indiscriminately execute covered modal commands. |
| app.rs, request_child_window | Queues a native child-window request; it does not mount a retained component tree in that child. |
| app.rs, Screen::paint_child_window_scene | Explicitly exposes a bounded child scene route while ordinary retained widgets remain constrained to the primary window. |
| [HAL-163](SPEC-HAL-163-Surface-Scoped-Scene-Partitioning.md), sections 10-11 | Surface-specific scenes are established engine infrastructure; full widget-based multi-window UI is expressly outside that foundation. |

The old build documentation's "Screen-owned root widget" does not describe
the actual retained ownership. The placeholder and missing modal update are
concrete integration gaps, not reasons to replace App or invent a second
application framework.

## 2. Additive Screen construction

**INV-410-MOUNT.** App-managed construction invokes one Screen mount operation,
which installs exactly one actual root under its supplied parent. WidgetTree
continues to own the widgets.

Add the following method to the existing public Screen trait:

```rust
fn mount(&mut self, cx: &mut ScreenFrameContext<'_>);
```

Its return type is unit. The operation installs into the supplied tree and
parent; it does not return a borrowed Widget, own a second tree or ask App to
infer topology from a Screen-local placeholder.

### 2.1 Default bridge and legacy compatibility

Existing implementations that override only build MUST continue to work.
The default mount implementation reborrows the existing context, invokes that
legacy build exactly once and discards its historical return value. The
existing App construction owner performs the same actual-root validation for
both paths.

The following are exact method definitions to place in the existing trait.
They specify defaults, not a standalone substitute Screen trait:

```rust
fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
    let mut legacy_cx = ScreenFrameContext {
        app: &mut *cx.app,
        tree: &mut *cx.tree,
        parent_node: cx.parent_node,
    };
    let _ = self.build(&mut legacy_cx);
}

fn build<'a>(
    &'a mut self,
    _cx: &'a mut ScreenFrameContext<'a>,
) -> &'a mut dyn crate::core::widget::Widget {
    panic!(
        "INV-SCREEN-CONSTRUCTION: implement Screen::mount or Screen::build"
    )
}
```

No new required associated type, generic method or non-object-safe bound is
added. Box<dyn Screen>, existing legacy implementations and existing caller
use of build keep their signatures. All existing default lifecycle, action,
input, modal and appearance hooks remain available.

App invokes mount for base Screens and modal Screens. An implementation
overriding mount takes precedence; App does not additionally invoke build.
An implementation overriding neither fails clearly at construction in every
build, rather than producing a blank Screen or implicit placeholder.

This compatibility bridge changes the missing-implementation diagnostic:
implementing neither method can now compile and fails when construction is
attempted. It is not claimed to retain compile-time enforcement of the old
single required method. That tradeoff avoids breaking existing implementations
while removing the irrelevant reference from new consumer code.

New examples implement mount. The legacy method is retained without an
automatic deprecation/removal campaign. No hidden constructor mode flag,
runtime feature switch or duplicated Screen stack is admitted.

### 2.2 Root contract

Mount installs one new direct root beneath cx.parent_node and may install
arbitrary lawful descendants below that root. The root must belong to the
supplied tree and construction operation. It is not an unrelated overlay,
a root from a previous mount, or whichever sibling happens to be last.

Reuse the existing exact insertion-delta validation. There is no new public
root registry or separate identity allocator. Do not retain node references
while invoking application code. HAL-407 handles qualify identities retained
by the application after installation.

Missing/multiple roots are construction invariant failures with operation and
Screen context in diagnostics. Do not silently choose one root or discard
additional roots. Candidate cleanup and application resources obey HAL-408.

Fallible application preparation may happen before mounting. A Screen may
explicitly handle a component Result and construct its own declared error
presentation, still satisfying the single-root contract. The framework does
not choose that product UI, catch arbitrary panics or invent a generic rollback.

The existing rebuild removes its old root before construction. This SPEC does
not add fallible transactional Screen replacement or restoration of prior
Screen fields. A future requirement to keep the previous view after failure
needs an explicit candidate/publication contract; it cannot be claimed from
this unit-returning mount API.

## 3. Retained update and structural change

**INV-410-UPDATE.** During each ordinary App retained update traversal, every
currently mounted active base Screen and every currently mounted modal Screen
receives exactly one update call, whether or not its root was rebuilt.

Preserve the existing base-before-modals order. Within the modal collection,
process bottom to top, calling update after that entry's own construction
decision. This extends the currently missing modal call; it does not create
a new frame phase or move action/input admission.

Inactive historical base Screens below the active stack entry are not part
of that traversal. Removed entries do not receive update. A newly mounted
eligible entry receives its first update in that traversal after mount.
No recursive traversal or second update is introduced by opening, closing
or rebuilding another Screen.

A covered modal may refresh retained data while remaining ineligible for
input. Update is not permission to execute its blocked commands, reclaim
focus/capture, settle another editor's transaction or bypass modality.
The existing top-modal/base action flush and qualified command admission
retain their separate rules.

Screen::update permits ordinary nonstructural value projection through the
actual tree. Structural insert/remove/reparent/replacement is requested and
settled through the existing lawful construction/deferred owner. Do not
perform it inside update, Layout or Paint.

### 3.1 Rebuild policy (binding amendment, 2026-12-27)

**INV-410-RETAIN.** A new entry needs construction. Thereafter the
default Screen::take_rebuild_flag returns false. Ordinary traversal
retains the installed root, widget handles and local state. The same
default applies to the active base, each modal and the legacy build
bridge. Screen::update continues under §3.

AppRoot::rebuild_active_view calls take_rebuild_flag once per considered
entry before deciding, including when its entry flag is already set.
Either request suffices. Consume the request once. Keep independent entry
flags, explicit requests, return from history and nested forwarding.
Rebuilding retires the old root and installs fresh handles. The default
mark_rebuild remains empty. A Screen may own a flag and override both
hooks when it needs to request structural changes itself.

This supersedes the earlier always-rebuild default for both construction
methods. Existing explicit policies retain their behavior. Applications
depending on reconstruction at every traversal must explicitly return
true from take_rebuild_flag. Ordinary property changes use retained
mutation and narrow invalidation. Do not infer policy from widget
types, method addresses or construction paths. No scheduler is added.

Verify an implementation supplying only mount, the legacy build bridge,
retained base and modal handles, repeated updates, a single explicit
rebuild, explicit always-rebuild behavior and fresh navigation mounts.

### 3.2 Local command settlement - binding scoped amendment (2026-12-21)

[HAL-425F](SPEC-HAL-425F-Ordinary-Application-Local-Command-Intake.md)
uses existing flush_pending_actions for application reduction and causally
required checked/editor projection. Screen::update is not called again inside
input draining and is not the sole publisher of an effect needed before the
next qualified input.

Genuine eligible local work permits the ordinary retained traversal even if
prior primary/ticker paint state was idle. Preserve INV-410-UPDATE's one call,
base-before-modals order, construction decisions and precise retained effects.
A logical command checkpoint does not force reconstruction, dirty Paint/Layout
or establish command execution permission for a covered modal.

## 4. Lifecycle and nested composition

Activation, visibility, attachment and ownership are separate facts.

| Event | Required interpretation |
| --- | --- |
| on_enter | Screen becomes active under the existing navigation/modal owner; not proof that its new widgets are already mounted. |
| on_leave | Screen loses that active role or leaves the stack; not a universal destructor for its document or job. |
| mount/rebuild | Actual widget construction with fresh concrete mount handles for replaced parts. |
| update | Nonstructural projection into current retained widgets. |
| root removal | Actual mount retirement, with tree/router/editor/action cleanup by their existing owners. |
| Screen object drop | Releases the Screen's application resources; it is not itself a hidden tree mutation. |
| Window/domain Closing | Ends delivery eligibility under HAL-162 independently of any retained document lifetime. |

The baseline stack can retain a Screen object after its previous root has
been removed when another Screen becomes active. Its old handles remain
retired; returning to that Screen mounts fresh widgets. A stored Screen object
does not certify live UI attachment.

**INV-410-BASE-RETIRE (2026-12-27).** Each base activation ends with
one on_leave. Clearing inactive history must not repeat it. At the next
ordinary construction traversal, an empty base stack retires its previous
mounted root through WidgetTree exactly once, even with a modal present.
A recycled slot cannot authorize removal of a different logical root.
Replacing only the widget at that same logical root preserves teardown ownership.
The host, independent siblings and surviving modal mounts stay attached.
If a base is revealed or installed, ordinary replacement mounts it with
fresh identity. Verify queued final Pop, Clear over history, modal survival,
stale read and write refusal, repeated traversal and return to history.

### 4.1 Plain components

Prefer the public component operations of HAL-408 for reusable subviews that
need no independent Screen lifecycle. The containing Screen owns the one
App integration boundary and forwards domain inputs/outputs explicitly.

A composition object may hold other composition objects. It never gives
widgets direct references to sibling widgets or Screens. The Constitution's
ban on Screen-to-Screen references remains intact.

### 4.2 Deliberately nested Screen implementations

Existing parent-mounted Screen use remains supported. The parent reborrows
the same App/tree with an explicit child parent and delegates construction
through mount. It owns the enclosing root; the child mounts its root beneath
that location.

A manually nested child is not also registered as an independent App-managed
Screen entry. Its parent is responsible for forwarding the relevant public
lifecycle, input/consumption, action settlement, retained update and rebuild
requests exactly once. Input forwarding respects the actual consuming result
and current domain/modal eligibility.

The parent must document which hooks it supports and how a child requests
navigation or modal work through the existing App owner. It must not swallow
a rebuild request, duplicate update via both manual and engine traversal, or
create a second stack/loop merely to host a component.

Existing behavior that intentionally delegates only a subset must be described
as that bounded host, not advertised as transparent Screen composition.
A generic automatic Screen-embedding adapter is not introduced by this SPEC.

### 4.3 Navigation and domain authority

Use existing navigation requests and qualified action settlement. A component
cannot navigate by mutating a sibling Screen's fields or by treating a native
parent/child window relation as a navigation hierarchy.

Where the existing NavigationHost, overlay, focus and domain contracts apply,
they remain authoritative. Ordinary non-navigation component composition is
not forced into a navigation model. No second stack, authoritative current
screen global or universal component navigation enum is added.

### 4.4 Local command participation - binding scoped amendment (2026-12-21)

HAL-425F binding uses the actual containing entry, composition window and
concrete mount. Plain and deliberately nested components retain the explicit
once-only forwarding required above. Framework pending discovery does not
traverse arbitrary objects or create another App-managed Screen entry.

Covered-modal intake is discoverable but suspended; its retained update
cannot execute blocked commands. Reveal rechecks actual pending work through
the existing owner. Actual root removal retires intake even if the Screen
object survives; application subject retargeting is a separate explicit
retire/fresh-binding operation. HAL-425F sections 9.2-9.5 own those policies.

## 5. Existing MWA and its precise boundary

Halcyon's multi-window architecture already exists. This work preserves its
existing identities, interaction-domain isolation, compositor ownership,
surface scenes and lifecycle-qualified signals. It does not restart MWA.

[HAL-082A](SPEC-HAL-082A-Multi-Window-Architecture-Amendment.md) makes a native
window an OS surface binding and raw-event ingress, not an owner of a tree,
renderer, compositor, layout or interaction semantics. Only the prescribed
InteractionDomainState is mandatory per-window state. Other state must have
its existing explicit system/surface/engine owner.

### 5.1 Capability boundary at the inspected revision

| Capability | Evidence and scope |
| --- | --- |
| Child native-window requests | Existing AppContext request_child_window path. Creating a request is not proof of a displayed child or mounted component. |
| Independent surface scenes | HAL-163 and the actual per-surface scene construction; no scene clone/fallback across surfaces. |
| Window/domain signal addressing and teardown | HAL-161/HAL-162 and SignalBus; delivery-time eligibility, bounded queue and no implicit rebinding. |
| Bounded child scene presentation | Screen::paint_child_window_scene, explicitly without a second retained widget tree. |
| Ordinary retained component mounted in any child window | Not supplied by the inspected Screen/child-window surface. HAL-163 expressly leaves the widget infrastructure outside its foundation. |
| Dock/undock, cross-window widget migration, persistence and native placement policy | Not established by these mechanisms and not implicitly adopted here. |

The distinction is part of the public integration contract. Documentation must
not call a scene-only child demonstration proof of arbitrary retained
multi-window application composition. It must also not describe MWA itself as
absent merely because that higher-level attachment surface is incomplete.

### 5.1.1 Legacy child-scene callback result

The public `Screen::paint_child_window_scene` boolean is dispatch acceptance.
`true` accepts this invocation's scene output and action regions for the named
child surface and stops dispatch. An accepted empty scene is valid.
`false` declines the child; all scene output and action regions emitted by that
invocation are discarded before another callback is considered.

App tries the existing top modal first, then the active base Screen. Each
invocation receives separate candidate scene/action-region output. If both
decline or neither exists, the child receives the existing empty scene with its
theme background and no action regions. No output is inherited from another
callback or surface.

This boundary owns scene and action-region publication only. It does not roll
back text shaping caches, application state or other callback effects, and it
does not define panic recovery. The hook remains the legacy scene-only route;
retained native views continue to use HAL-411 and `ScreenContext::open_window`.

### 5.2 Constraints on retained multi-window composition

The Scientific Research Workbench requires independently usable views in
multiple windows. That remains an explicit qualification requirement of the
DX program. Before a retained child-view attachment API can be implemented,
its owning contract must resolve these integration points:

1. Which existing engine owner attaches the retained root to a surface/domain,
   and validates attachment lifetime without giving semantic ownership to
   the OS window.
2. How the one ordinary global layout pass receives the correct root
   constraints and produces surface-qualified scene extraction.
3. How input, focus, capture, IME, overlays and semantic actions resolve only
   within their legitimate interaction domain.
4. How mounting, closing, reattachment and stale results retire the correct
   root/registrations without moving or copying unauthorized ownership.
5. How shared application data projects into independent views and
   single-surface FormBinder scopes.
6. Which public operation creates the view attachment, its success/failure
   result, and how the developer observes unsupported or retired targets.

These were unresolved attachment-design obligations in the initial adoption,
not an instruction to an implementer to choose an architecture. The coordinated
2026-12-04 adoption of
[HAL-411](SPEC-HAL-411-Retained-Window-View-Attachment.md) and its owning amendments
now resolves their contract: disjoint retained ScreenHost subtrees in one
persistent tree, one common Layout invocation, explicit domain/surface
qualification, owner-ordered teardown and an additive Screen window API.
Implementation and consumer qualification remain open; no per-window trees,
multiple Layout passes or implicit forest are adopted.

No workaround may clone a SceneGraph, mount into an unrelated primary root,
treat WindowId as a widget reference, share a FormBinder across surfaces, or
launch one hidden independent App per child merely to claim completion.

Shared domain objects/jobs may outlive a view or window. Closing a destination
prevents further delivery to it under HAL-162; a new window does not inherit
its endpoint, request authority or mount handles. Explicit restoration creates
new UI attachment identity from application data.

## 6. Complete minimal application after the additive change

This complete design fixture uses the adopted mount method plus HAL-407.
It demonstrates the same count/Label behavior without a Screen-owned dummy
Widget. It is not claimed to compile or run against the inspected baseline,
where these additions are not implemented.

```rust
use halcyon::core::app::{
    App, AppConfig, Screen, ScreenContext, ScreenFrameContext,
};
use halcyon::core::appearance::ButtonMaterialPolicy;
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::{EdgeInsets, FlexParams};
use halcyon::core::widget_tree::{WidgetHandle, WidgetTree};
use halcyon::prelude::{Button, Flex, Label};
use std::cell::Cell;
use std::rc::Rc;

fn main() {
    let mut config =
        AppConfig::new("Halcyon - Hello World").with_size(440.0, 260.0);
    config.theme.button_material_policy = ButtonMaterialPolicy::SdfV3;
    App::new(config).run(HelloWorld {
        rebuild: true,
        clicks: 0,
        pending_clicks: Rc::new(Cell::new(0)),
        status: None,
        displayed_clicks: 0,
    });
}

struct HelloWorld {
    rebuild: bool,
    clicks: u64,
    pending_clicks: Rc<Cell<u64>>,
    status: Option<WidgetHandle<Label>>,
    displayed_clicks: u64,
}

impl Screen for HelloWorld {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let column = cx.mount_child(Box::new(
            Flex::column()
                .with_padding(EdgeInsets::all(20.0))
                .with_spacing(12.0),
        ));
        let greeting = cx.tree.add_child(
            column, Box::new(Label::new("Hello, world!")), None, 0,
        );
        cx.tree.set_flex(greeting, FlexParams::fixed(24.0));

        let pending_clicks = Rc::clone(&self.pending_clicks);
        let button = Button::with_text("Click me").on_click(move || {
            pending_clicks.set(
                pending_clicks.get().checked_add(1)
                    .expect("pending click count overflow"),
            );
        });
        let button = cx.tree.add_child(column, Box::new(button), None, 0);
        cx.tree.set_flex(button, FlexParams::fixed(42.0));

        self.displayed_clicks = self.clicks;
        let status = cx.tree.add_child(
            column,
            Box::new(Label::new(format!("Clicks: {}", self.displayed_clicks))),
            None,
            0,
        );
        cx.tree.set_flex(status, FlexParams::fixed(23.0));
        self.status = Some(
            cx.tree.widget_handle::<Label>(status)
                .expect("freshly installed HelloWorld Label"),
        );
    }

    fn handle_input(
        &mut self,
        _event: &FusedInputEvent,
        _cx: &mut ScreenContext<'_>,
    ) -> bool {
        false
    }

    fn flush_pending_actions(&mut self, _cx: &mut ScreenContext<'_>) {
        let pending = self.pending_clicks.replace(0);
        self.clicks = self.clicks.checked_add(pending)
            .expect("click count overflow");
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        let clicks = self.clicks;
        if clicks == self.displayed_clicks {
            return;
        }
        let Some(status) = self.status.as_ref() else {
            return;
        };
        let text = format!("Clicks: {clicks}");
        tree.update_widget(status, |label, invalidation| {
            invalidation.invalidate_layout();
            label.set_text(text);
        }).expect("current HelloWorld status mount");
        self.displayed_clicks = clicks;
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}
```

Construction mounts the actual root once for this retained Screen. The Button
emits pending activations; flush_pending_actions updates the Screen-owned count;
update projects a changed count into the current Label and reports layout
invalidation for potentially changed text metrics. The legacy rebuild-flag
pattern is explicit. No field exists solely to satisfy a borrowed return.

HAL-407's earlier complete build-based example remains a compatibility witness.
Both examples must be qualified after implementation, with the same visible
behavior and current ownership rules.

## 7. Qualification and acceptance

| Witness | Required result |
| --- | --- |
| New mount-only Screen | Complete counter compiles and runs without a placeholder Widget; exactly one actual root. |
| Existing build-only Screen | Default bridge calls the old build once; root, lifecycle, actions and output remain correct. |
| Both overrides | App invokes mount once and does not also invoke build. |
| Neither override | Clear all-build construction failure; no blank successful screen. |
| Object safety/borrowing | Box<dyn Screen> remains usable; bridge needs no unsafe lifetime extension; mount retains no context borrow. |
| Root selection | Existing overlay siblings cannot become the mounted Screen root; missing/multiple roots fail explicitly. |
| Retained base and modals | Each eligible base/modal update runs once without mandatory rebuilding; covered modal refresh does not grant input. |
| Inactive stack entry | No accidental update of removed mounts; returning remounts fresh handles and retains only explicitly longer-lived application state. |
| Manual nested Screen | Parent forwards its declared hooks once; child rebuild request is honored; no second App or double registration. |
| Partial component failure | HAL-408 cleanup holds within Screen construction; no false transactional old-Screen recovery claim. |
| MWA preservation | Existing native child, domain isolation, per-surface scene and signal teardown paths retain behavior. |
| Window closes during delayed work | Delivery eligibility and component/request lifetime are both checked; no fallback to another window or new mount. |

Use real base and modal consumers, native and existing Web routes where the
changed App/Screen code is shared. A trait-only compilation fixture is necessary
for the additive bridge but cannot prove modal updates or visible retained
behavior. Native MWA claims require actual native window/domain evidence.

The retained child-view implementation and qualification gap in section 5.2
must remain visible in qualification records. HAL-411 resolves the design
contract; adopting it does not close the product gap or establish arbitrary
multi-window retained composition. This does not block the independently
bounded Screen construction/update contract.

## 8. Constitutional consistency and delivery status

| Authority | Preservation |
| --- | --- |
| HAL-002 A/C | The real retained tree owns Widgets; Screens retain identities and application data. |
| HAL-002 B/D | Existing construction, update, deferred navigation and owned ingress boundaries remain. |
| HAL-002 E/F | No window/app adapter acquires geometry, rendering, focus, capture or scheduler authority. |
| HAL-018 | Only the adopted mount bridge, root law and modal retained-update addition supersede the relevant legacy description. Other Draft clauses remain Draft. |
| HAL-082A/HAL-151 | OS windows remain transport; interaction domains retain their owners. |
| HAL-161/HAL-162 | Existing transport, Closing/Closed finality and delivery checks are unchanged. |
| HAL-163 | Single global layout and exclusively surface-scoped scenes remain binding. |
| HAL-207/HAL-354 | Single-surface binding and effect-driven retained invalidation remain unchanged. |

Adoption establishes the exact additive Screen API and modal-update obligation.
It does not certify their source implementation, legacy compatibility builds,
runtime behavior or full retained multi-window support.

No source implementation, release, version bump, remote publication or
consumer migration is performed by this document.
