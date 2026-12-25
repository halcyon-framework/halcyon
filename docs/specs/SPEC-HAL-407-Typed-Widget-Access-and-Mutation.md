# SPEC-HAL-407: Typed Widget Access and Mutation

- **Author:** JC
- **Date:** 2026-12-03
- **Status:** Binding - additive public API contract. Implementation and consumer qualification are not claimed.
- **Layer:** WidgetTree identity, scoped application access and retained invalidation.
- **Depends on:** HAL-002, HAL-002A, HAL-087, HAL-148, HAL-154, the adopted composite-editor clauses of HAL-101, HAL-354, HAL-406 and PM-018.
- **Extends:** HAL-087's scoped-access contract. HAL-354 remains the invalidation authority.
- **Related work:** [Developer workflows (#9)](https://github.com/halcyon-framework/halcyon/issues/9) and [public API design (#10)](https://github.com/halcyon-framework/halcyon/issues/10).

## 1. Consumer problem and inspected baseline

An application creates a Label, retains its identity and later changes its text.
The application knows the concrete type at construction. Repeating an Any
downcast at every use exposes the storage representation without adding domain
information. Retaining a raw node slot also leaves the intended lifetime unclear.

The same operation must remain correct when an inspector is removed, another
inspector reuses its slot, an asynchronous result arrives, or a component is
instantiated several times. A static type alone cannot distinguish those mounts.

Source observations below refer to revision
3fef6bbb3995699fd62c7b2f41e542b623baaeee:

| Source | Observed responsibility |
| --- | --- |
| [hello_world.rs](../../examples/hello_world.rs) | Screen construction retains `Option<NodeId>`; update resolves the node, downcasts to Label, changes text and explicitly dirties layout. |
| [widget_tree.rs](../../src/core/widget_tree.rs), alloc_node_id | NodeId slots are recycled through free_list. |
| widget_tree.rs, concrete_mount and allocate_concrete_mount | The tree already qualifies concrete installations by tree lifetime, TreeWidgetId and a nonwrapping mount generation, with lazy liveness storage. |
| widget_tree.rs, replace_widget_only | A genuine replacement preserves the tree node identity but retires the old concrete mount and installs a new one. |
| widget_tree.rs, take_widget and restore_widget | A temporary layout lease preserves concrete mount lineage. |
| widget_tree.rs, WidgetNode::widget_mut | Registered internal composite editors require their owning context instead of arbitrary mutable access. |
| [label.rs](../../src/widgets/label.rs), Label::set_text | The setter updates text and selection storage; it has no tree argument and does not itself invalidate the retained tree. |
| [widget/mod.rs](../../src/core/widget/mod.rs), WidgetDowncast | External Widget implementations already participate in the ordinary downcast contract. |

These observations establish the reuse decision, not a new runtime test result.
HAL-010 and the general lifecycle proposal in HAL-037 retain their declared
Draft status. Neither their older names nor their conceptual examples replace
the effective HAL-087/HAL-148 identity contracts.

## 2. Scope and ownership

This SPEC adds a typed view of existing tree-owned mount identity and scoped
access to existing mounted widget state. WidgetTree remains the sole owner of
nodes, widget Boxes, structural relations and concrete mount lifecycle.

It introduces no widget store, global registry, reference-counted Widget,
application framework, message system, Screen replacement, frame phase or
automatic dependency graph. Existing constructors, Widget implementations,
boxed heterogeneous trees and public node APIs retain their compatibility.

The handle answers "which concrete mounted widget?" It does not answer "who may
perform this operation?", "is this editor session current?", "which document
revision does this result describe?" or "does this window still accept work?".
Those questions remain with their actual owners.

The additions are ordinarily available when implemented; no feature flag or
alternative runtime selects them. Existing APIs need not be migrated merely
to adopt this SPEC.

## 3. WidgetHandle

The public type is `WidgetHandle<W: Widget + ?Sized>`, exported from
halcyon::core::widget_tree. `WidgetHandle<Label>` identifies one concrete mounted
Label. `WidgetHandle<dyn Widget>` is its type-erased identity form.

### 3.1 Identity and ownership

**INV-407-MOUNT.** A handle captures the existing tree lifetime, tree-managed identity and concrete
mount lineage. It MUST reuse the existing concrete-mount owner. Private
representation may change; a second generation authority or independent
registry is forbidden.

A handle contains no Widget reference and owns no Widget, node, tree, Screen,
window, document or editing session. Cloning or dropping it neither mounts,
unmounts nor prolongs the life of those objects. Retained identity metadata is
allowed for as long as a caller retains a handle; no retired widget resources
or engine cache history may be pinned by that metadata.

The type parameter is invariant. Safe Rust must not manufacture a differently
typed handle through a variance conversion. Construction and field access are
private. There is no Default, public integer constructor, unchecked cast,
Deref, DerefMut, deserialization or conversion from WidgetInternalId.

Handles implement Clone, Debug, PartialEq, Eq and Hash without requiring the
widget type to implement those traits. They are not Copy. Equality and hashing
identify the same captured mount within the process, never just a node slot.
They implement Send and Sync as owned identity metadata without requiring W to
be Send or Sync. This permits transporting identity with owned results; it
grants no cross-thread WidgetTree access.

Debug output is diagnostic, not a persistence format or a capability constructor.
Applications persist their own document/component keys and deliberately resolve
new current handles when restoring a UI.

### 3.2 Validity transitions

| Event | Disposition of an existing handle |
| --- | --- |
| Ordinary state/property update | Same mount; handle remains current. |
| Layout, painting, reflow, resize or presentation change | Same mount; no identity replacement. |
| An admitted topology operation that preserves the actual mount | Handle remains current; a saved NodeId is not its authority. |
| Temporary take/restore of the exact widget for layout | Same lineage; access while leased is unavailable, not a new mount. |
| Genuine replacement, including replacement by the same Rust type | Old handle is permanently retired. |
| Node/subtree removal or owning tree destruction | Old handle is permanently retired. |
| New tree, reopened Screen or reused node slot | No resurrection or implicit successor binding. |
| Visibility, availability or window activity change without removal | Mount identity may remain current; operation-specific eligibility is checked separately. |

No is_alive observation is a substitute for validation at use. This SPEC does
not add an unqualified handle-local liveness API.

## 4. Public access surface

The following are exact API declarations for implementation, not runnable
examples against the baseline release. Widget and NodeId retain their existing
public definitions. The methods belong to the existing WidgetTree.

```rust
pub fn widget_handle<W: Widget>(
    &self,
    node: NodeId,
) -> Result<WidgetHandle<W>, WidgetAccessError>;

pub fn any_widget_handle(
    &self,
    node: NodeId,
) -> Result<WidgetHandle<dyn Widget>, WidgetAccessError>;

pub fn typed_widget_handle<W: Widget>(
    &self,
    handle: &WidgetHandle<dyn Widget>,
) -> Result<WidgetHandle<W>, WidgetAccessError>;

pub fn resolve_widget<W: Widget + ?Sized>(
    &self,
    handle: &WidgetHandle<W>,
) -> Result<NodeId, WidgetAccessError>;

pub fn read_widget<W: Widget, R>(
    &self,
    handle: &WidgetHandle<W>,
    read: impl FnOnce(&W) -> R,
) -> Result<R, WidgetAccessError>;

pub fn update_widget<W: Widget, R>(
    &mut self,
    handle: &WidgetHandle<W>,
    update: impl FnOnce(&mut W, &mut WidgetInvalidation) -> R,
) -> Result<R, WidgetAccessError>;
```

`WidgetHandle<W>` supplies this method for both sized and erased W:

```rust
pub fn erase(&self) -> WidgetHandle<dyn Widget>;
```

### 4.1 Capture and recovery

widget_handle validates the current occupied node and its concrete type before
capturing its mount. any_widget_handle performs the same capture without a
requested concrete type. These are explicit observations of the node that
exists NOW. A stale raw NodeId cannot be made safe retrospectively: capturing
its new occupant does not recover the old widget.

The natural construction path captures the handle immediately after successful
ordinary tree installation, before publishing it to another component.
Construction helpers may combine those steps without changing installation,
on_mount, role assembly, Deferred wiring or first-layout sealing semantics.

typed_widget_handle validates the original erased mount and the requested type.
It never resolves another mount by type, key, sibling order or logical item.
Erasure retains the same identity and does not loosen validation.

resolve_widget validates the handle and returns the node's current slot for
interoperation with an existing node-based owner API. The result is a scoped
observation. Use it immediately under the same owner without intervening
structural mutation, callback reentry or asynchronous suspension. Persist the
handle, not the resolved slot.

A resolved NodeId grants no operation that the receiving legacy API or its
owner contract forbids. In particular it cannot bypass a sealed role or the
composite editor transaction.

### 4.2 Read and mutation

**INV-407-BORROW.** read_widget validates, borrows only the selected W, calls the closure exactly
once and returns its owned result. An error calls it zero times. It must not
invalidate layout, paint, geometry or hit-test caches.

update_widget validates before obtaining the mutable widget borrow. It calls
the closure exactly once on success, then ends that borrow before applying
the reported invalidation through the existing tree owner.

Neither closure can return a borrow derived from its widget argument in R.
The declaration's independent R and closure lifetime must enforce that
restriction in safe Rust. Results may contain copied/owned data or independent
application references; those references must not be aliases into the Widget.

The closure receives neither WidgetTree nor node ownership. It cannot remove,
replace, remount or reparent the selected widget through this API. Whole-value
assignment, mem::replace, swapping a downcast W, or retaining a peer reference
is not an admitted state update under HAL-087, even where ordinary Rust syntax
could express it. The API does not claim that every semantic violation of
a public mutable object is statically preventable.

Application owners may call these operations only at their existing lawful
construction, deferred settlement or retained-update boundary. Access does not
make structural mutation legal in Screen::update. No new access method is added
to Widget EventContext, Widget UpdateContext, LayoutContext or PaintContext.

Layout/Paint calls to update_widget are rejected before the closure. Existing
phase authority is reused; no global mutable tree pointer or ambient application
context is introduced. Renderer preparation and asynchronous workers acquire no
new mutable tree capability.

### 4.3 Restricted roles

**INV-407-OWNER.** Registered internal composite editor children are not ordinary application
targets. read_widget and update_widget reject direct access to those roles with
OwnerContextRequired. Owned snapshots and changes go through the adopted
CompositeEditorOwnerContext contract.

Obtaining or resolving an identity is not access to the child state. A handle
to an ordinary composite HOST also does not authorize a child-dependent method
that requires an owning context. Existing construction-only and owner-context
checks must remain effective.

Other owner-specific restrictions remain in their owning contracts. This SPEC
does not impose a new prohibition on otherwise valid programmatic changes to
disabled, read-only or unfocused ordinary widgets.

## 5. Mutation and retained invalidation

WidgetInvalidation is a public, borrow-scoped effect collector in
halcyon::core::widget_tree, created only by update_widget. It exposes:

```rust
pub fn invalidate_paint(&mut self);
pub fn invalidate_layout(&mut self);
pub fn invalidate_paint_subtree(&mut self);
pub fn invalidate_layout_subtree(&mut self);
```

The methods report effects of this operation on the selected widget and its
actual dependent subtree. They do not address an arbitrary peer, call layout,
request a platform redraw, publish a frame, schedule animation or change state.
There is no public constructor, Clone, Default, retained callback or tree escape.

**INV-407-EFFECT.** The collector starts empty. Repeated reports coalesce. Local layout includes
local paint; subtree layout includes the affected subtree paint. A report never
clears existing dirtiness from another operation. The tree applies the resulting
union after the W borrow ends, through mark_paint_dirty, mark_layout_dirty,
mark_subtree_paint_dirty and mark_subtree_dirty as applicable.

Use a subtree report only for a dependency actually inherited by those children.
A known local paint-only change must not dirty layout or unrelated descendants.
An unchanged operation reports nothing and leaves existing clean state clean.

An arbitrary `&mut W` does not reveal the meaning of its mutations. The framework
MUST NOT infer complete effects from a changed type ID, content_key, every setter
being named set_*, or a comparison of arbitrary Widget bytes. It MUST NOT
unconditionally dirty layout "for safety". The operation's semantic owner
reports the narrowest necessary effect under HAL-354 and PM-018.

A higher-level property API may report effects automatically only when its
own contract defines the actual comparison and full dependency effect. This
SPEC does not silently change the return type or semantics of Label::set_text
or any existing setter.

The callback's R may itself be `Result<T, E>`. The outer Result reports access,
and the inner result reports application operation success. Returning an inner
Err does not roll back earlier mutation or discard reported invalidation.
Callers validate fallible application input before changing a widget whenever
atomic failure is required.

The helper does not catch panics, retry a closure or promise transactional
rollback. If unwinding occurs, already recorded effects must not be silently
lost before unwinding leaves the tree owner. This is bookkeeping, not a general
guarantee that an application may resume after an invariant panic.

## 6. Failure contract and validation order

WidgetAccessError implements Debug, Display and std::error::Error. Its public
variants are:

| Variant | Meaning |
| --- | --- |
| NodeMissing | An explicit capture received a currently unoccupied or out-of-range NodeId. |
| WrongTree | The handle belongs to another tree lifetime. |
| RetiredMount | The captured installation no longer exists, even if its tree ID or slot now has a successor. |
| TemporarilyUnavailable | The exact mount is currently leased out by the engine; no replacement is inferred. |
| TypeMismatch { expected: &'static str, actual: &'static str } | A capture or typed recovery requested a different concrete Widget type. Type names are diagnostic, not identity. |
| OwnerContextRequired | The requested state access belongs to a qualified operation owner. |
| WrongPhase | Mutable access is requested from a forbidden execution phase. |

For a handle operation, validate in this order:

1. Required operation phase, before entering user code.
2. Tree lifetime.
3. Captured liveness and current tree-ID/mount match.
4. Temporary engine lease.
5. The requested operation's role restriction.
6. Concrete type for a typed borrow or typed recovery.
7. Acquire the one borrow and execute once.

Capture uses current node existence in place of handle tree/liveness checks.
An erased handle does not fabricate a concrete type check. All concrete typed
borrows still check their actual downcast; an inconsistent custom WidgetDowncast
implementation fails explicitly rather than using unchecked pointer casts.

**INV-407-VALIDATE.** Validation and use occur under the same tree borrow. No asynchronous suspension,
hidden retry, slot relookup after a user callback, or check-then-use gap is
admitted. No successful callback is replayed after an error.

Errors carry enough operation/expected-type context through Display and caller
context to diagnose the failure without dumping widget contents or domain data.
Expected retirement in a dynamic application is a typed outcome, not a panic.
Allocation exhaustion and pre-existing construction/seal invariants retain
their existing hard-failure contracts.

## 7. Complete minimal consumer

This is the complete minimal application against the adopted contract, not
a claim that the new API compiles against the baseline release. It preserves
the inspected program's window size, material choice, padding, spacing, fixed
child heights, checked count increment and existing App/Screen lifecycle.
The callback records pending activations; the Screen owns the count and applies
those activations in flush_pending_actions, preserving HAL-207's model boundary.

```rust
use halcyon::core::app::{
    App, AppConfig, Screen, ScreenContext, ScreenFrameContext,
};
use halcyon::core::appearance::ButtonMaterialPolicy;
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::{EdgeInsets, FlexParams};
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::{WidgetHandle, WidgetTree};
use halcyon::prelude::{Button, Flex, Label};
use std::cell::Cell;
use std::rc::Rc;

fn main() {
    let mut config =
        AppConfig::new("Halcyon - Hello World").with_size(440.0, 260.0);
    config.theme.button_material_policy = ButtonMaterialPolicy::SdfV3;
    App::new(config).run(HelloWorld {
        placeholder: Label::new(""),
        rebuild: true,
        clicks: 0,
        pending_clicks: Rc::new(Cell::new(0)),
        status: None,
        displayed_clicks: 0,
    });
}

struct HelloWorld {
    placeholder: Label,
    rebuild: bool,
    clicks: u64,
    pending_clicks: Rc<Cell<u64>>,
    status: Option<WidgetHandle<Label>>,
    displayed_clicks: u64,
}

impl Screen for HelloWorld {
    fn build<'a>(
        &'a mut self,
        cx: &'a mut ScreenFrameContext<'a>,
    ) -> &'a mut dyn Widget {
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
        &mut self.placeholder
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

The callback-owned Cell stores only an exact count of pending unbound Button
activations, not the application count or a reference to its model. Settlement
consumes them once; multiple independent clicks are not lost through a boolean
flag. This is a local intent sink, not primitive value binding or a second
Action System. The Screen's scalar count is the application authority.

The handle is captured once at actual installation; updates need no caller
downcast or raw-slot assumption. It identifies the tree-owned Label and does
not contain that Label. A rebuild deliberately captures a successor handle.

Label's intrinsic text measurement can change, so this operation reports layout
invalidation. The cached displayed count advances only after successful update.
The handle-capture and update expect calls assert this application's
fresh-construction and fixed-mount invariants. They are not the error policy for dynamic inspectors.
A dynamically retired target must instead be handled through the explicit
WidgetAccessError disposition appropriate to that component's operation.

The legacy placeholder and rebuild flag remain visible here because HAL-407
does not redesign Screen construction. Their presence is a source-grounded DX
obligation for the composition/integration investigation, not an endorsement
that the entire minimal application has already reached its final ergonomic
form. A later change must qualify the same complete behavior again.

## 8. Dynamic and heterogeneous use

An application may keep `Vec<WidgetHandle<dyn Widget>>` for differently typed
mounted roots and keep concrete handles privately inside each component.
It may recover a specific type through typed_widget_handle when that operation
is part of its declared public contract. Routine component communication should
use that component's public operations, not inspect private descendants.

A delayed result may transport a handle because it transports identity, not
a UI reference. Its application recipient must still validate request, document,
revision and component lifetime before applying it at a lawful UI boundary.
A live widget is not proof that the result is still semantically current.

No helper automatically finds a replacement by component key, document key,
Rust type or window. Rebinding after a deliberate remount captures and publishes
a new handle. The old handle remains retired forever.

## 9. Implementation constraints and cost

The owner implementation belongs with the existing WidgetTree and its public
exports. It reuses id_to_node, concrete mount generation and lazy liveness.
Lookup uses the existing identity index; it must not scan the whole tree.

Capture may incur the existing mount's lazy identity allocation. Cloning a
handle may retain that small identity record. Read and successful update add
no per-call registry entry, history, subscription or persistent allocation.
Actual callback work and existing invalidation propagation retain their costs.
No universal constant-time claim is made for ancestor or subtree invalidation.

Do not route through node_mut merely to perform a read or a failed/no-op update
if that would unconditionally invalidate unrelated cached state. Use the existing
owner's internal access path while preserving all of its role/lifetime checks.

No dependency on a third-party arena, unsafe unchecked downcast, runtime
reflection framework, derive macro or new allocator is required by this contract.

## 10. Required qualification

Qualification belongs to the implementation unit; this design document does not
report these witnesses as executed.

| Boundary | Required observable result |
| --- | --- |
| External consumer | A custom Widget and a Label can be captured, read and updated through public APIs without private access or caller-written downcasts. |
| Static typing | A Label handle cannot be used as a Button handle; handles cannot be manufactured from integers; widget borrows cannot escape the closures. |
| Trait bounds | Clone/Eq/Hash and metadata Send/Sync do not require those traits on W; erased identity round-trips through checked recovery. |
| Removal and reuse | Remove a Label, reuse its node slot for another Label, then use the old handle: closure count zero and RetiredMount. |
| Same-node replacement | Preserve TreeWidgetId while replacing the concrete Box: old handle rejects; freshly captured handle succeeds. |
| Wrong tree | Equal numeric node/tree IDs in two trees never admit a foreign handle. |
| Layout lease | The exact leased mount is unavailable during the lease and current after exact restoration, without a new generation. |
| Restricted role | Direct internal-editor read/mutation refuses; the normal owning transaction still works. |
| Phases and aliasing | Forbidden mutation never enters the closure; no extra mutable tree capability reaches Widget callbacks or render phases. |
| Effects | No-op stays clean; local paint preserves layout/clean siblings; geometry change invalidates correctly; inherited effects touch only their actual scope. |
| Failure | Access error runs no closure; inner application error preserves actual applied effects; no retry or false success. |
| Composition | Two instances, nested components and a removed/recreated inspector preserve independent handles and state. |
| Retention | Repeated mount/remove cycles leave no engine-held retired-widget cache growth; user-retained handle metadata is distinguished from live widget resources. |

Use owner-local tests for private mount/lease mechanics and public integration
or rustdoc compile-failure tests for consumer contracts. Extend existing
suitable fixtures where they already establish the boundary. Runtime paint
proof is required for retained projection claims, not inferred from a setter
value or compilation.

The minimal counter and the relevant SRW removed/recreated-inspector sequence
are the paired consumer witnesses. Do not construct the entire hypothetical
SRW application merely to qualify this bounded access contract.

## 11. Compatibility and constitutional consistency

| Authority | Preservation |
| --- | --- |
| HAL-002 Pillar A | Widgets remain retained and owned by the real tree. |
| HAL-002 Pillar B | Access executes at existing owner phases; invalidation is applied after the widget borrow. |
| HAL-002 Pillar C | Durable handles contain identity, not references. |
| HAL-002 Pillar D | Application results remain owned data; access adds no input/action interpretation. |
| HAL-002 Pillar E | No renderer or GPU contract changes. |
| HAL-002 Pillar F | No new owner of frames, focus, capture, layout, navigation or windows. |
| HAL-087 / HAL-148 | Tree-managed identity and concrete mount validity remain distinct; no widget-local routing IDs. |
| HAL-101 / HAL-154 | Qualified editor transactions and sealed required roles remain intact. |
| HAL-354 / PM-018 | Mutation reports real effects; scheduling and type safety do not substitute for invalidation. |

No constitutional amendment or retirement of existing public API is adopted.
The legacy mutable surface's semantic restrictions are not claimed to become
fully statically enforceable. A later source migration or removal needs its
own explicit compatibility decision.

## 12. Delivery status

At adoption, the inspected source has the reusable identity, ownership and
invalidation mechanisms described in section 1. The public WidgetHandle,
WidgetInvalidation and access methods specified here are not implemented or
qualified by this document.

Implementation completion requires the full public path, error behavior,
documentation and the relevant witnesses above in one ordinary runtime.
Neither this adopted design nor a short rewritten counter closes issues #8-#12.

## 13. Checked updates of ordinary Label text - 2026-12-09

**Status: Binding, additive operation.** The current-source Hello World counter
and reusable Composition readouts explicitly project captions to retained
Labels. Consumers should not have to store a second copy of already available
displayed text or repeatedly account for the same Label layout dependency.

In the existing `halcyon::core::widget_tree::WidgetTree`:

```rust
pub fn set_label_text<'a>(
    &mut self,
    handle: &WidgetHandle<Label>,
    text: impl Into<Cow<'a, str>>,
) -> Result<bool, WidgetAccessError>;
```

This updates one ordinary, already mounted Label and does not change its
concrete identity. Execute synchronously at an existing lawful construction,
deferred settlement or retained-update boundary. Reuse `update_widget` once,
including its phase, tree, concrete mount, temporary lease, owner-role, type
and effects admission in the same order **even for equal text**. A refusal
preserves the widget, selections and all existing dirty/cache state. An
identity handle itself grants no additional context.

After admission, convert the input once into an ordinary `std::borrow::Cow<str>`.
Compare the resulting UTF-8 bytes with the current Label text. `Ok(false)`
means those bytes were already present: do not call the setter, allocate or
copy a replacement string, or report effects. Preserve current selection,
drag state and dirtiness. `Ok(true)` means the changed bytes have been
installed through the existing `Label::set_text` once, applying its existing
HAL-315 selection behavior (clear selection and end a drag on changed source).
Report layout on the target through the current scoped effect collector,
including paint and ordinary upward geometry dependencies. Changed text can
change intrinsic measurement. Do not separately report unrelated subtree
effects, call layout or paint, or request a new frame.

Accept a borrowed `&str` or owned `String` without requiring callers to name
`Cow`. For ordinary borrowed input, obtain owned text only after observing
changed bytes. For an owned `String`, move the value into the existing Label
setter on change without a second copy, preserving its selection text handling.
Caller conversions themselves are not constrained or retained. There
is no observation, subscription, queue, data-source ownership, notification
or additional retained state. Do not change `Label::set_text`, its field
compatibility, allowed callers, or arbitrary `update_widget` inference.
Other widget/property operations retain their existing semantic owners.

Use the operation in the real counter and the ordinary Composition Label
readouts. The counter may retain its numeric guard to avoid even formatting
an unchanged count. Consumers that already have a plain text value can use
the Label's current text and need no mirrored caption for comparison. No
change to editable TextField/form policy, schema replacement, worker admission,
mount/retirement or visual design. Qualify equal/changed retained scene
behavior, existing selectable-label behavior, checked adverse boundaries, and
a real external consumer before advertising availability.

## 14. Checked projection of ordinary TextField value - 2026-12-09

**Status: Binding, additive operation.** The current Composition editor and
Experiment Editors each compare an owned application value with a mounted
TextField, call the ordinary setter, and report layout. Comparing the raw
request is insufficient when the existing TextField byte limit truncates
it. A value that will not change the document can otherwise reset the caret
and selection and dirty layout.

In the existing `halcyon::core::widget_tree::WidgetTree`:

```rust
pub fn set_text_field_text(
    &mut self,
    handle: &WidgetHandle<TextField>,
    text: &str,
) -> Result<bool, WidgetAccessError>;
```

The caller still selects the value and the lawful time to apply it. Reuse
`update_widget` once for the exact mounted field, including phase, tree,
concrete lifetime, lease, owner-role and type checks before any widget
action, even for an equal value. A registered internal composite editor
is refused with `OwnerContextRequired`; its owning context remains the
only admitted path. An ordinary disabled, read-only or unfocused field
retains its existing programmatic replacement eligibility.

After admission, use the TextField owner's existing byte-limit policy.
Take the longest UTF-8 prefix within the configured maximum, or the full
input when there is no limit. Compare that effective borrowed text with
the field's actual document bytes. Do not copy it just to compare. If the
bytes are equal, return `Ok(false)` without running the setter. The text
buffer, caret, selection, editing state, local layout cache and retained
dirty/cache state at the call are unchanged. Report no effects.

If the bytes differ, install the effective text once through the same
owner-local replacement as `TextField::set_text`. Use the existing
caret/smooth-presentation snap, end-of-text cursor and collapsed selection,
stale local layout cache, and layout-dirty flag. Report local layout with
the existing scoped effects mechanism and return `Ok(true)`. Layout
covers paint and ordinary upward geometry dependencies. Do not emit user
edit callbacks or FormBinder writes, fabricate input or focus, start
animation/frame work, remount the field, or report unrelated subtree effects.

The ordinary public `TextField::set_text` remains an explicit replacement,
including its existing reset semantics for identical input. The two
operations share the TextField owner's byte-limit and replacement code.
No new text normalization, session inference, observer, dirty flag, owner
lease, required-role escape, frame rule, or TextArea API is introduced.

Adopt the operation in the ordinary editable projection of Composition
and in Experiment Editors. Preserve the Composition editor's existing
`input_error`, pending-draft and projection-admission gates. Leave all
scratch storage, service authority, focus/IME rules and published-schema
replacement in their existing owners. Qualify equal clamped UTF-8,
changed clamped text, direct-setter compatibility, retained effects,
silent programmatic updates and the checked refusal boundaries.

## 15. Common contract for checked retained-property projection - 2026-12-25

**Status: Binding, additive operation-family contract.** This section governs
operations explicitly specified as checked retained-property projections here
or in a widget's adopted contract. It does not reinterpret arbitrary existing
methods merely because their names begin with set_.

A checked projection installs an application-selected property in one exact
ordinary mounted widget. The application owns the value, domain meaning,
formatting and lawful projection time. WidgetTree owns access admission and
effect application. The concrete property operation owns effective-value
comparison and the dependency class of its change. WidgetTree remains the sole
widget owner; no property store, observation graph or second binding authority
is introduced.

**INV-407-PROPERTY-ADMISSION.** Reuse update_widget exactly once. Its existing
phase, tree lifetime, concrete mount, temporary lease, owner-role and concrete
type checks precede input conversion, property comparison and mutation, even
for an equal value. Error variants and validation order remain those of
section 6. Refusal performs no input conversion, mutation or invalidation.
Equal content never authorizes use of an invalid mount or a protected child.

**INV-407-PROPERTY-EFFECTIVE.** Compare the property's effective input under
its existing owner-defined policy. Examples are the admitted UTF-8 prefix for
TextField and the documented scalar clamp for ProgressBar. Reuse that policy
rather than invent a second normalization. Whole-widget equality, arbitrary
Widget-byte comparison, method-name inspection and inferred dependency effects
are forbidden. Each operation documents its exact equality and effect.

**INV-407-PROPERTY-QUIET.** An equal effective value returns Ok(false) without
calling the replacement setter, replacing retained storage, allocating a
replacement for ordinary borrowed text, changing interaction or editor state,
or reporting invalidation. It preserves any pre-existing dirtiness; equality
must not clear work belonging to another operation. Input conversions supplied
by a caller retain their own ordinary Rust costs and behavior.

**INV-407-PROPERTY-EFFECT.** A changed effective value uses the existing
property owner's replacement path and reports only its declared necessary
local or inherited effect through the existing collector. Intrinsic text
measurement dependencies require local layout including paint and ordinary
upward geometry invalidation. A known paint-only value change must not dirty
layout. No operation requests a frame, runs layout or paint, changes topology,
or dirties unrelated fragments.

**INV-407-PROPERTY-RESULT.** The public operation returns
Result<bool, WidgetAccessError>: false means its declared effective property
was already installed; true means it installed the changed property and
reported its declared effect. Neither result certifies presentation, resource
readiness or application request relevance. No transaction, rollback, retry or
multi-widget atomicity is added.

**INV-407-PROPERTY-OWNER.** Programmatic projection does not fabricate input,
emit user-edit/action callbacks, commit a draft, bind application data, or
acquire focus, capture, availability, frame or editor-session authority.
Protected composite children still require their existing owning context.
Existing ordinary legacy setters retain their compatibility and semantics;
update_widget remains available for operations whose effects the caller owns.

The existing Label, TextField and ImageView projections retain sections 13,
14 and HAL416 respectively. In particular, ImageView keeps its resource and
intrinsic-size effect classification. This common contract does not replace
those operation-specific decisions or retroactively qualify implementation.

Applications may use their own existing revision domains to avoid pure
preparation work. Such caching belongs to the actual data/view owner and must
not treat an attempted or refused projection as successful, reuse a cache for
a different concrete mount, merge independent revision domains, or substitute
a hash for exact property equality. No framework RevisionGate or global
application revision follows from this contract.

## 16. Checked compact-readout content and determinate progress - 2026-12-25

**Status: Binding, additive operations.** These operations extend section 15
to the existing HAL350 compact readouts and HAL211 determinate ProgressBar.
They are ordinary public WidgetTree methods:

~~~rust
pub fn set_status_badge_text<'a>(
    &mut self,
    handle: &WidgetHandle<StatusBadge>,
    text: impl Into<Cow<'a, str>>,
) -> Result<bool, WidgetAccessError>;

pub fn set_readout_label<'a>(
    &mut self,
    handle: &WidgetHandle<LabelValueReadout>,
    label: impl Into<Cow<'a, str>>,
) -> Result<bool, WidgetAccessError>;

pub fn set_readout_value<'a>(
    &mut self,
    handle: &WidgetHandle<LabelValueReadout>,
    value: impl Into<Cow<'a, str>>,
) -> Result<bool, WidgetAccessError>;

pub fn set_progress_value(
    &mut self,
    handle: &WidgetHandle<ProgressBar>,
    value: f32,
) -> Result<bool, WidgetAccessError>;
~~~

The types are the existing widgets::readout::{StatusBadge,
LabelValueReadout}, widgets::progress_bar::ProgressBar and
std::borrow::Cow. No replacement widget type or new public trait is required.

| Operation | Effective comparison after admission | Changed-value effect |
| --- | --- | --- |
| set_status_badge_text | Exact UTF-8 bytes against StatusBadge::text() | Local layout and its existing paint/upward dependencies |
| set_readout_label | Exact UTF-8 bytes against LabelValueReadout::label() | Local layout and its existing paint/upward dependencies |
| set_readout_value | Exact UTF-8 bytes against LabelValueReadout::value() | Local layout and its existing paint/upward dependencies |
| set_progress_value | Existing ProgressBar clamp to 0.0..=1.0, followed by f32 == against the stored value | Local paint only |

Text conversion occurs once after access admission. For ordinary borrowed
input, obtain owned text only after observing changed bytes. For an owned
String, move its buffer into the existing setter on change without a second
copy. Changed text invokes the corresponding ordinary setter once; preserve
its existing local bookkeeping. LabelValueReadout retains its present label
region even for an empty label. No string formatting, parsing, trimming,
status inference, severity change or appearance change is introduced.

Progress normalization and replacement belong to ProgressBar. Its checked
projection and ordinary construction/setter paths share the existing clamp
policy in that owner. WidgetTree must not maintain a second clamp rule.
An out-of-range request whose clamped value is already stored is a no-op.
Numeric equality treats signed zeros as equal. This addition introduces no
finiteness validator or altered legacy NaN behavior: f32 == remains false
for NaN, so a NaN request is not an equal-value no-op. No additional guarantee
about rendering nonfinite values is made. Value projection changes neither
the optional label nor the chosen Track, Bar, Pill or Radial presentation,
and owns no timing, smoothing, task or completion semantics.

Qualification must establish the common admission/no-op contract and these
different geometry effects through existing owner-local fixtures. Equal text
preserves retained buffers; changed text becomes visible in the ordinary next
scene with correct geometry dependencies. Changed determinate progress changes
its retained paint while preserving completed layout and clean sibling local
fragments; equality after clamp remains quiescent. Old handles must refuse
after removal/replacement even when the new occupant has identical content,
and a deliberately captured successor must accept its first projection.
A public external consumer must use the operations without private access,
caller-written downcasts or manual invalidation. Existing TODO and Showcase
consumers use the new checked operations at their original lawful boundaries,
without acquiring application-specific framework behavior. Source, retained
scene and consumer proof are separate from physical presentation acceptance.
