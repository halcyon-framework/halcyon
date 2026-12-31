# SPEC-HAL-408: Component Composition and Lifecycle

- **Author:** JC
- **Date:** 2026-12-03
- **Status:** Binding - composition and lifecycle contract. New API implementation and consumer qualification are not claimed.
- **Layer:** Application composition over the existing WidgetTree and App lifecycle.
- **Depends on:** HAL-002, HAL-002A, HAL-087, HAL-101's adopted editor contract, HAL-148, HAL-154, HAL-207, HAL-354, HAL-406 and HAL-407.
- **Related work:** [Developer workflows (#9)](https://github.com/halcyon-framework/halcyon/issues/9) and [public API design (#10)](https://github.com/halcyon-framework/halcyon/issues/10).

## 1. Consumer problem and decision

A developer should be able to build a small inspector, understand it locally,
publish it as an ordinary Rust crate, mount several instances and combine it
with independently developed components. The containing application must not
need the inspector's private node layout, internal widget types or source code.

A component may grow to contain a dynamic collection of other components.
That increase in composition must not require every constituent to share a
global application enum, inherit a framework base class or adopt one storage,
subscription, dependency-injection or reactive architecture.

This SPEC defines the ownership and lifetime contract for that composition.
It deliberately reuses ordinary Rust objects/functions and the existing tree
and App boundaries. It does not introduce a mandatory Component trait,
component registry, virtual tree, second scheduler or plugin host.

### 1.1 Inspected baseline

Source observations refer to revision
68061914dc9dc6cb5f45b2ea7c2495b14ada2e11.

| Existing source/contract | Reused mechanism and limit |
| --- | --- |
| [application-structure.md](../guide/application-structure.md), Parent mounting | A parent can reborrow its existing App/tree into a ScreenFrameContext with an explicit child parent. Module boundaries are recommendations, not runtime authorities. |
| [app.rs](../../src/core/app.rs), ScreenFrameContext | Construction already has an explicit tree and parent_node; mount_child transfers a Box into that tree. |
| [widget_tree.rs](../../src/core/widget_tree.rs), add_child/remove_node | The tree owns installation, structural links, mount hooks, concrete mount retirement and engine removal bookkeeping. |
| widget_tree.rs, set_flex | Layout properties have their existing tree-owned mutation and invalidation path. |
| [app_root.rs](../../src/core/app/app_root.rs), rebuild_active_view | App currently discovers exactly one newly installed root for each built Screen; ordinary composition must fit that boundary. |
| HAL-154 and the adopted HAL-101 clauses | Required structural roles have explicit assembly/sealing and qualified editor access; they are not arbitrary application component slots. |
| [HAL-407](SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md) | The adopted typed identity/access surface supplies mount-qualified handles; it is not yet a qualified implementation at this revision. |
| [HAL-402](SPEC-HAL-402-Tree-Owned-Composite-Widget-Construction.md) | Withdrawn historical proposal. It grants no new construction or transaction authority. |

The old Screen::build return value and manual lifecycle forwarding remain
integration obligations. Their existence does not justify recreating the
withdrawn composite-construction architecture.

## 2. Component boundary

**INV-408-LOCAL.** A reusable component's public contract MUST be sufficient to
construct, use and retire it without accessing its private descendants.

A component is an application composition unit. It may contain ordinary owned
application data, other composition objects, mount handles and explicit ports.
It is not necessarily a Widget or Screen. A Widget remains the engine-owned
layout/input/paint participant and cannot own another mounted Widget.

A component contract declares:

1. Construction inputs, required explicit services and supported host location.
2. Public input values and operations, including their lawful call boundary.
3. Owned outputs or intents and who accepts them.
4. Any externally attachable roots or named slots, including layout responsibility.
5. The lifetime of registrations, jobs, drafts and pending operations it owns.
6. Failure, retirement and remount behavior.

These facts belong in the ordinary Rust API and its documentation. They do
not require a runtime descriptor, reflection schema or standard method names.

The application may compose concrete types, enums or its own object-safe trait
where heterogeneity actually exists. A shared business enum covering every
component, a central downcast table and changes to framework source are not
requirements for installing an ordinary new component crate.

### 2.1 Encapsulation and layout

Private handles stay private. A public root handle is an attachment/identity
boundary, not permission to inspect arbitrary child types or overwrite sealed
roles. A named public slot has an explicit owner and lifetime.

The containing layout owns placement and constraints for a component root.
The component owns layout of its private descendants. Neither party writes
authoritative geometry computed by the engine. A component requiring multiple
public roots must declare their ownership and joint retirement; a component
used directly as an App-managed Screen must satisfy that Screen's root contract.

Host and component must not both remove the same subtree independently.
A parent may own removal of the whole subtree while children own retirement
of their application resources. That division is explicit, not inferred from
which Rust object is dropped first.

### 2.2 Independent instances

Two instances of the same component may present the same domain object.
Their mounts, local editing state, subscriptions, pending requests and public
ports remain distinct unless the application explicitly shares a particular
owner. A document key is not a component instance identity.

Shared domain state is allowed through explicit application ownership.
Two views may receive the same immutable snapshot without sharing widget
ownership, focus, selection, editing session or Undo authority.

Nesting depth must not change the meaning of a component's input or output.
A parent translates or routes an owned output explicitly; it does not
reinterpret private widget callbacks through a global service locator.

## 3. Construction and publication

**INV-408-PUBLISH.** Construction does not publish a usable component until its
declared required parts and registrations are ready.

These are logical lifecycle states, not a required framework enum:

| State | Legal observations and obligations |
| --- | --- |
| Prepared | Owned configuration/data is validated; no mounted identity is promised. |
| Constructing | Candidate widgets belong to the real tree; temporary candidate handles stay inside the constructing owner. |
| Mounted | Required structure is complete and sealed when its existing owner requires; public ports may be published. |
| Retiring | New component-addressed work is refused; outstanding work is cancelled, detached or retained according to its actual owner. |
| Retired | No public port admits work for this instance; captured old mounts cannot identify a successor. |

The existing App phase/owner decides when construction or removal is legal.
A function named mount is not a capability to mutate during input routing,
Screen::update, Layout or Paint. Ordinary state-only updates remain at their
existing admitted mutation boundary.

A parent creates its actual intended container and mounts ordinary children
beneath it using the existing construction context. It may reborrow that
context for a child; the child gets no second App, renderer, frame loop or tree.
A retained reference to that temporary context is forbidden.

### 3.1 Required structure and dynamic collections

HAL-154's required role wiring remains single-assignment and sealed by its
existing first-layout boundary. A reusable component must finish required
wiring before publishing readiness; missing wiring is not a recoverable
"empty component" convention. Genuine replacement follows the existing mount
transition, not assignment through an arbitrary mutable Widget reference.

An ordinary dynamic child collection is not automatically a sealed role.
It may add/remove members at the lawful structural boundary under its actual
owner. A role-specific contract can restrict that operation. Removing a
required editor/content child beneath a surviving sealed host is not made
legal by calling that child a component.

HAL-101's layout-discovered editor declarations remain pure manifests whose
application occurs at the existing subsequent structural boundary. They do
not authorize generic lazy child installation during Layout or an extra
layout pass.

### 3.2 Partial initialization and failure

Fallible preparation should precede tree mutation where the dependency allows
it. If later construction fails, the constructing owner MUST retire the
candidate subtree and candidate-owned registrations before returning failure
or allowing ordinary input/layout to observe it as a complete component.

Cleanup uses the real WidgetTree removal and the actual registration owners.
It does not replace widgets with sentinels, silently leave half a component
mounted, suppress removal bookkeeping or catch an arbitrary partially mutated
panic and continue.

An ordinary Result failure must preserve independently mounted siblings and
their application resources. The implementation may use private Rust guards
for application resources; their Drop cannot acquire hidden tree access.
Explicit tree cleanup happens while the legitimate construction owner has
the borrow.

No universal rollback is promised. A component must not perform an irreversible
domain effect as an unacknowledged side effect of mounting. If its public
operation explicitly includes an external effect, its owner defines acceptance,
compensation and failure. Undoing that effect is not WidgetTree's job.

When preserving a previous view during a failed replacement is required, the
application prepares the candidate and defines the publication decision
explicitly. The baseline App Screen rebuild removes the old root before build;
this SPEC does not pretend that path already provides transactional replacement
or restores a mutated Screen object on failure.

## 4. Mounted operation and communication

A component exposes domain-meaningful inputs/outputs wherever those concepts
exist: a selected dataset, draft changes, a requested analysis or a selection
projection. The host should not need "find the third Label and set its text".

HAL-407 provides scoped access for the component's private mounted widgets.
A state update validates the handle at use and reports actual semantic
invalidation. Equal inputs may produce no work. A simple component may retain
its last projection to avoid repeated formatting or dirtying; that cache is
derived state, never a competing domain authority.

A collection update is not automatically an atomic transaction. Earlier
successful projections remain applied if a later target is retired.
Domain commit and per-view projection have separate outcomes. No helper
replays already applied callbacks or silently advances a failed projection's
revision.

Widget callbacks produce the existing lawful values/intents. They do not call
another component while keeping an active widget/tree borrow. A subsequent
application owner settles the intent and calls the next component with the
appropriate bounded context. HAL-207, HAL-020 and existing event routing keep
their own semantics.

## 5. Retirement, remount and resources

**INV-408-RETIRE.** The lifetime owner MUST end admission for the retiring
instance before a queued operation can be applied to a successor instance.

An ordinary removal has the following owner responsibilities. Their
implementation can share the existing settlement operation; they are not new
frame phases.

1. Withdraw or invalidate the instance's externally addressable ports and
   pending activation qualifications through their actual owners.
2. Decide the disposition of owned subscriptions, requests, timers and work.
   Cancel component-owned work; detach or retain work owned by a longer-lived
   document/application according to that owner's contract.
3. Remove the owned subtree at the lawful structural boundary. Let the tree,
   router, editor, action, signal and rendering owners perform their existing
   removal/retirement bookkeeping.
4. Drop application composition state and resources that have no remaining
   owner. Do not retain retired widgets through caches or callbacks.

A normal Rust Drop can release an owned sender, cancellation token or RAII
registration. It cannot itself mutate a retained tree through a stored
reference, raw pointer, global registry or hidden callback. Dropping a view
struct containing handles does not remove its widgets.

A parent removing the whole subtree may retire descendants together. It must
still dispose of descendants' external resources. Repeated teardown must not
remove a new occupant of a recycled NodeId. Revalidate a mount handle immediately
before a separate removal; never resolve once and defer a raw slot.

Mount, visibility and semantic session are distinct lifetimes. Hiding a tab
need not destroy it. Destroying a view need not destroy its document or job.
Keeping a widget mounted need not keep its original editing request current.

Restoration uses application-owned durable identifiers and data. A remount
captures fresh handles and creates fresh admission lifetime. It never revives
old subscriptions, gesture continuations or stale results merely because the
same document, title or Rust type appears again.

## 6. Complete reusable composition module

This complete module specifies consumer use of the existing construction API
and adopted HAL-407 access API. It is a design fixture, not a compilation claim
against the inspected release. The application calls mount/unmount only from
its lawful structural owner and update from its retained update boundary.

The example deliberately needs no framework Component trait. Each readout
keeps its own private status handle and projection cache. The pair owns its
root and the two composition objects. The surrounding Screen keeps the
returned pair and forwards explicit application values to update.

```rust
use halcyon::core::app::ScreenFrameContext;
use halcyon::core::layout::FlexParams;
use halcyon::core::widget_tree::{
    WidgetAccessError, WidgetHandle, WidgetTree,
};
use halcyon::prelude::{Flex, Label};

#[derive(Debug)]
pub enum MountError {
    EmptyTitle,
    Access(WidgetAccessError),
}

impl From<WidgetAccessError> for MountError {
    fn from(error: WidgetAccessError) -> Self {
        Self::Access(error)
    }
}

struct Readout {
    status: WidgetHandle<Label>,
    displayed: u64,
}

impl Readout {
    fn mount(
        cx: &mut ScreenFrameContext<'_>,
        title: &str,
        initial: u64,
    ) -> Result<Self, MountError> {
        if title.trim().is_empty() {
            return Err(MountError::EmptyTitle);
        }
        let root = cx.mount_child(Box::new(Flex::column()));
        let result = (|| {
            let caption = cx.tree.add_child(
                root, Box::new(Label::new(title)), None, 0,
            );
            cx.tree.set_flex(caption, FlexParams::fixed(24.0));
            let status = cx.tree.add_child(
                root, Box::new(Label::new(format!("Samples: {initial}"))),
                None, 0,
            );
            cx.tree.set_flex(status, FlexParams::fixed(24.0));
            Ok(Self {
                status: cx.tree.widget_handle::<Label>(status)?,
                displayed: initial,
            })
        })();
        if result.is_err() {
            cx.tree.remove_node(root);
        }
        result
    }

    fn show(
        &mut self,
        tree: &mut WidgetTree,
        samples: u64,
    ) -> Result<(), WidgetAccessError> {
        if samples == self.displayed {
            return Ok(());
        }
        let text = format!("Samples: {samples}");
        tree.update_widget(&self.status, |label, invalidation| {
            invalidation.invalidate_layout();
            label.set_text(text);
        })?;
        self.displayed = samples;
        Ok(())
    }
}

pub struct ReadoutPair {
    root: WidgetHandle<Flex>,
    left: Readout,
    right: Readout,
}

impl ReadoutPair {
    pub fn mount(
        cx: &mut ScreenFrameContext<'_>,
        titles: [&str; 2],
        samples: [u64; 2],
    ) -> Result<Self, MountError> {
        let root = cx.mount_child(Box::new(Flex::column()));
        let result = (|| {
            let root_handle = cx.tree.widget_handle::<Flex>(root)?;
            let mut child_cx = ScreenFrameContext {
                app: &mut *cx.app,
                tree: &mut *cx.tree,
                parent_node: root,
            };
            let left = Readout::mount(&mut child_cx, titles[0], samples[0])?;
            let right = Readout::mount(&mut child_cx, titles[1], samples[1])?;
            Ok(Self { root: root_handle, left, right })
        })();
        if result.is_err() {
            cx.tree.remove_node(root);
        }
        result
    }

    pub fn update(
        &mut self,
        tree: &mut WidgetTree,
        samples: [u64; 2],
    ) -> Result<(), WidgetAccessError> {
        self.left.show(tree, samples[0])?;
        self.right.show(tree, samples[1])
    }

    pub fn unmount(&mut self, tree: &mut WidgetTree)
        -> Result<(), WidgetAccessError>
    {
        let node = tree.resolve_widget(&self.root)?;
        tree.remove_node(node);
        Ok(())
    }
}
```

All raw NodeIds above are immediate construction/removal locals under the same
tree borrow. No asynchronous work retains them. If the second title is empty,
the first candidate readout and the pair root are removed before failure
returns; an already mounted neighboring pair is untouched. The example has
no external registrations to compensate.

The private Readout need not store a root because its parent owns removal of
the complete pair. A standalone independently removable Readout would retain
its own root handle and declare that ownership. That difference follows from
use, not from a mandatory framework base type.

If a parent Screen removes the pair's entire subtree itself, it drops the
pair object after that removal rather than invoking unmount again. On a separate successful unmount,
the caller drops the pair; on failure it still owns the pair and can handle
the error without losing its cleanup responsibility. Expected retirement errors in a dynamic host are handled explicitly. Wrong-tree/type
errors expose integration defects and are not silently treated as successful
removal.

The module is intentionally narrower than a complete App: HAL-407 supplies a
complete entry-point-to-update application, while this witness isolates
reusable composition and candidate cleanup. Qualification must embed this
module into a real App, then into a parent owned by a separate consumer crate.
An isolated function test alone does not establish that integration.

## 7. Extension and dynamic composition boundary

Independent component crates may define their own concrete state, public input
and output types, constructors and optional application traits. An application
may choose a factory at runtime and mount the returned ordinary component.
That does not require loading executable libraries at runtime.

A heterogeneous host may erase its own component behavior behind an object-safe
trait and retain an erased root handle for placement. The component retains
concrete private widget handles. Checked erasure at the host boundary must not
become repeated consumer downcasting into private descendants.

No binary ABI, sandbox, dynamic-library unloading, version negotiation,
untrusted-code execution or hot replacement of executable code is adopted.
Those capabilities would require their own explicit requirements and owners.
An external component cannot obtain global input, navigation, render, theme
or window authority by declaring itself an extension.

The Scientific Research Workbench's extension pressure is satisfied only when
separately developed components can participate through documented public
contracts. A demonstration that modifies framework internals for each component
does not qualify independence.

## 8. Qualification

Qualify the complete small application and these relevant SRW intersections.
The criteria below are obligations for implementation/consumer qualification,
not assertions that the current source has passed them.

| Witness | Required result |
| --- | --- |
| Two instances | Same component type, same domain key, different local drafts and mount handles; no cross-update or cross-removal. |
| Independent crate | Construct/use/retire through public API with private fields inaccessible; no framework-source edit or hidden global registration. |
| Nested composition | Three independently understandable levels; parent knows public ports and roots, not private topology. |
| Heterogeneous dynamic collection | Different ordinary component types inserted/removed through the host's public boundary; no compulsory application-wide message enum. |
| Partial construction | Failure after a sibling candidate is installed removes only the candidate unit, retires registrations and leaves established neighbors usable. |
| Role integrity | Ordinary dynamic children work; removing/rebinding a sealed required role is rejected by its existing owner. |
| Repeated retirement | Subtree removal retires old handles and external subscriptions; same-slot successor never receives predecessor work. |
| Different resource lifetimes | A view-owned request cancels while an explicitly document-owned analysis continues after view removal. |
| Borrow and phase | No UI references escape construction/update; structural work is deferred from routed callbacks and never occurs during Layout/Paint. |
| Projection failure | A failed target does not replay prior successful updates or advance its own cached revision. |
| Long-running use | Repeated mount/remove and failed initialization do not accumulate engine-held retired resources or component registrations. |
| Empty/simple case | A two-widget component has no mandatory registry, service container, type erasure or asynchronous machinery. |

For the SRW terminal sequence, retire inspector E1, fail E2's construction,
then mount E3 for the old document with a new mount and the preserved
document-owned draft. Late E1 work must not enter E3; E2 leaves no resident
subtree or subscription; the longer-lived document job follows its own owner.

## 9. Authority and compatibility

| Governing authority | Preserved boundary |
| --- | --- |
| HAL-002 A/C | The real WidgetTree owns widgets; persistent relations are identifiers, not UI references. |
| HAL-002 B/D | Existing construction, deferred mutation, data ingress and action settlement own execution order. |
| HAL-002 E/F | Components add no renderer, geometry, focus, capture, frame or window owner. |
| HAL-087/HAL-148/HAL-407 | Stable tree identity, concrete mount validity and application instance identity remain distinct. |
| HAL-101/HAL-154 | Qualified editor transactions and sealed required structural roles remain authoritative. |
| HAL-207 | Application binding, snapshots and widget/model isolation remain authoritative. |
| HAL-354 | Real property/topology effects use existing invalidation and retained projection. |
| HAL-018 | App-managed Screen construction and navigation remain with the actual App owner; the historical Draft is not adopted wholesale. |

This SPEC does not remove existing constructors, Screen implementations,
callbacks or node APIs. It does not revive HAL-402 or prescribe a new
application architecture. Any future convenience surface must remove
demonstrated consumer work while preserving these ownership and failure laws.

## 10. Delivery status

This document establishes a concrete composition/lifecycle contract over
existing mechanisms and HAL-407's additive design. The included consumer
module is not yet compiled against an implemented HAL-407. No complete SRW,
runtime extension host, transactional Screen rebuild or universal component
rollback is claimed.

Implementation acceptance requires real public consumer integration,
lifetime/failure witnesses and documentation of the supported boundary.
Document adoption alone does not complete issues #8-#12.

## 11. Initial consumed construction recipes - 2026-12-04

**Status: Binding, additive first construction slice.** This section specifies
the initial common construction surface. It does not replace the ordinary
component contracts in sections 2-5 or claim that the full qualification in
section 8 has been delivered. HAL-410's Screen integration remains independent.

### 11.1 Consumer need and scope

The existing Hello World and TODO footer construct ordinary Flex subtrees with
repeated boxing, parent slots, set_flex calls, type recovery and retained
identity capture. The actual widgets, layout configuration and tree operations
already exist. The initial API removes that repetitive assembly without
introducing new state, layout, lifetime, property or scheduling authority.

Expose the following additive declarations from halcyon::core::composition.
The recipe structs have private fields. The public Mount and Children traits
name their owned output types; installation and tuple lowering are private
implementation contracts in this first slice.

```rust
pub trait Mount: private::Sealed {
    type Output;
}

pub trait Children: private::SealedChildren {
    type Output;
}

pub fn widget<W: Widget>(widget: W) -> WidgetRecipe<W>;
pub fn flex<C: Children>(layout: Flex, children: C) -> FlexRecipe<C>;

pub fn mount<R: Mount>(
    tree: &mut WidgetTree,
    parent: NodeId,
    recipe: R,
) -> Result<R::Output, MountError>;
```

The concrete recipe types are WidgetRecipe<W>, CapturedWidgetRecipe<W>,
FlexRecipe<C> and CapturedFlexRecipe<C>. They implement Mount with these
associated outputs:

| Recipe | Output |
| --- | --- |
| WidgetRecipe<W> | () |
| CapturedWidgetRecipe<W> | WidgetHandle<W> |
| FlexRecipe<C> | C::Output |
| CapturedFlexRecipe<C> | (WidgetHandle<Flex>, C::Output) |

Each recipe provides a consuming `with_flex(self, params: FlexParams) -> Self`.
The two uncaptured recipe types provide a consuming capture method returning
their corresponding captured recipe. Capturing a leaf and capturing a container
use the same HAL-407 concrete-mount authority. There is no capture by default.
No Clone or Copy bound is imposed on an owned Widget or recipe.

Children is implemented for the empty tuple and heterogeneous tuples of one
through eight Mount elements. Its Output is the corresponding tuple of child
outputs, including unit outputs. Children are installed in tuple order. Arbitrary
nesting is supported; runtime collections and further tuple convenience are not
required by this first slice. Ordinary Rust functions in external crates may
return these recipes, including opaque impl Mount types, and may compose an
external Widget through widget(W). No framework component trait or global
registration is required. This initial closed recipe vocabulary does not
retire the existing direct construction API, and does not settle a future
public extension contract for specialized composite recipes.

Add one forwarding method to the existing ScreenFrameContext:

```rust
pub fn mount<R: Mount>(
    &mut self,
    recipe: R,
) -> Result<R::Output, MountError>;
```

It calls composition::mount with its actual tree and parent_node. It adds
neither another Screen construction path nor any change to the Screen trait.
The existing build and mount_child behavior, including legacy callers, remains
unchanged.

### 11.2 Installation and effects

A recipe is consumed once. Constructing it does not install a widget, register
a subscription or allocate a mounted identity. The actual supplied Widget is
transferred to the existing WidgetTree::add_child operation exactly once.
Initial placement uses the ordinary existing add_child(parent, Box::new(w),
None, 0) behavior; if explicitly supplied, with_flex applies the existing
set_flex operation to that installed node. No geometry is assigned directly.

flex installs its supplied existing Flex, then installs its children beneath
that node in declaration order. It does not translate Flex configuration into
a second layout model. Nested recipes use the same tree. No dummy parent,
genuine replacement, second tree, separate mount generation, per-node
subscription, heap-erased recipe, or global construction traversal is required.
The normal tree storage and its existing costs remain.

An uncaptured widget is not required to initialize lazy concrete-mount liveness
storage for this API. A requested capture uses widget_handle after successful
ordinary installation. A captured Flex's public output is returned only after
its required declared children have been installed. Successful outputs are
owned values, not borrows into the tree. Capture retains no widget ownership.

This is ordinary tree-defined composition, not arbitrary role assembly.
widget(W) is suitable for Widgets already prepared for ordinary installation,
including hosts whose internal roles are established by their existing owner.
It does not promise to complete an unwired external structural role. flex
accepts the actual Flex layout only, not a generic container with arbitrary
children. Existing HAL-101/HAL-154 and other specialized owner contracts remain
in force. The new surface grants no permission to attach to a closed role,
perform structural mutation in Screen::update or bypass existing action
settlement.

### 11.3 Failure and lifetime

MountError implements Debug, PartialEq, Eq, Display and std::error::Error:

```rust
pub enum MountError {
    WrongPhase,
    ParentMissing { parent: NodeId },
    Access(WidgetAccessError),
}
```

The public operation refuses Layout/Paint before mutation using the existing
phase authority, then rejects an absent parent. The supplied parent is an
immediate current NodeId observation, not a new lifetime token; callers use
HAL-407 resolution for retained targets and obey existing structural admission.

An ordinary capture failure returns Access and retires only that candidate
root with the existing remove_node operation. If any child installation
returns Err, the enclosing newly constructed Flex root and its successful
candidate descendants are removed before returning failure. Independent
existing siblings remain installed. Cleanup follows ordinary removal and
invalidation; it does not promise to restore clean caches, prior App state
or arbitrary Widget::on_mount side effects. Do not catch invariant panics,
retry installation or invent transactional rollback.

Removing an installed subtree follows the existing structural owner and
retires its captured handles. No recipe, output tuple or handle owns the
installed Widget. Dropping a returned output does not unmount anything.

### 11.4 Consumer witnesses and bounded acceptance

The small consumer has a column with a greeting, a Button and one captured
Label. Its existing callback, application-owned pending count, retained
projection, exact spacing, padding and fixed child sizes remain unchanged.
The following is a construction excerpt, not a new Screen integration API:

```rust
let ((), (), status) = cx.mount(flex(
    Flex::column()
        .with_padding(EdgeInsets::all(20.0))
        .with_spacing(12.0),
    (
        widget(Label::new("Hello, world!"))
            .with_flex(FlexParams::fixed(24.0)),
        widget(button).with_flex(FlexParams::fixed(42.0)),
        widget(Label::new(format!("Clicks: {}", self.displayed_clicks)))
            .with_flex(FlexParams::fixed(23.0))
            .capture(),
    ),
)).expect("Hello World composition");
self.status = Some(status);
```

The nontrivial existing consumer is TODO's complete footer band in
examples/todo/screens/home.rs: divider, wrapped trailing footer, completion
group, progress, match and selection/status captions, flexible spacer and
four severity-qualified count readouts. Re-express that exact composition
using the new recipe surface, retaining typed handles only for the eight
actual mutable widgets (four counts, progress and three Labels). Keep the
existing Planner, captions, projection comparisons, paint/layout effects,
fixed widths, spacing, padding, alignment, wrap and severity semantics.
Use HAL-407 checked projection rather than consumer downcasts for those
handles. No change to other application composition or data/interaction owners.

Qualify the complete counter and actual TODO footer, public nested
heterogeneous construction including a custom Widget, opt-in capture and
normal retirement, missing parent/phase refusal, and ordinary failure
cleanup with a pre-existing sibling. Compare actual retained output and
geometry to the ordinary construction path. Check that the added static
construction path creates no obligatory handle/subscription state. Use
existing tests and runtime harnesses at the affected owner boundaries;
native visible evidence and Web qualification must match the actual
claimed behavior and platform support. Preserve the existing examples
and public constructors. Report the first slice independently; do not
claim that general dynamic component composition, rich composite adapters,
HAL-410 integration, reactivity or the whole SRW have been completed.

## 12. Scoped children and named construction results - 2026-12-04

**Status: Binding, additive continuation of section 11.**

The implemented section 11 consumer now returns deeply nested tuples for the
actual TODO footer. Its output pattern mirrors the entire layout hierarchy,
including discarded unit values. This is unnecessary coupling between
application state and presentation topology. Showcase also constructs ordinary
children in Rust loops, with existing explicit sibling z_order values.
These are observed consumer needs, not reasons for a new runtime or
replacement of the working tuple API.

### 12.1 Public contract

Add to the existing halcyon::core::composition module:

```rust
pub struct MountScope<'a> {
    // private construction borrow and parent
}

pub struct BuildChildren<F, O> {
    // private consumed closure and output typing
}

pub fn build<F, O>(children: F) -> BuildChildren<F, O>
where
    F: FnOnce(&mut MountScope<'_>) -> Result<O, MountError>;

impl MountScope<'_> {
    pub fn mount<R: Mount>(
        &mut self,
        recipe: R,
    ) -> Result<R::Output, MountError>;
}
```

These declarations specify the public type and signature surface; the comment
fields are not literal implementation structs. BuildChildren implements
Children<Output = O> and the existing private sealed lowering for the stated
closure bound. It is not a Mount recipe and installs no root of its own.
The containing Flex remains the actual parent of children created through it.
Existing tuples, including their exact output shapes, remain valid. MountScope
has no public constructor, tree access, parent setter, Clone or stored App
capability. It is supplied only by the actual private Children installation.

The closure may borrow caller-owned data and consume owned values; it needs no
'static, Send, Sync or Clone bound. It executes exactly once, synchronously,
after its containing Flex is installed, under the same real construction
operation. It may use normal Rust branches, loops, nested recipes and named
output structs. Its output type is independent of its temporary construction
borrow. No reference into that context may escape. No automatic child
factory, persistent component scope, subscription or rerun is introduced.

All four existing recipe types additionally expose:

```rust
pub fn with_z_order(self, z_order: i16) -> Self;
```

The existing default is zero; an explicit value is passed unchanged to the
ordinary add_child call. Repeated builder calls take the last value.
Capture preserves configured placement regardless of builder call order.
This is the existing sibling z_order field, not a new renderer layer or
an authority to assign geometry. Insertion order remains invocation order.

### 12.2 Installation and failure

MountScope::mount delegates to the existing section 11 mount operation
with its private current tree and parent. Nested installations and any
returned errors obey exactly the existing phase, parent, capture and
candidate-removal rules. There is no second installer, node representation,
phase or identity. No closure call occurs merely from preparing BuildChildren.

If a child mount returns Err, that child's candidate has already been
removed according to section 11. A caller may explicitly handle that error
inside the closure and proceed, or propagate it. If the closure returns Err,
the enclosing newly installed Flex and all still-installed candidate
descendants are removed by the existing FlexRecipe failure path.
Unrelated siblings remain. Do not retain or publish usable component
handles/registrations before the enclosing construction succeeds.
The API does not claim rollback of arbitrary external side effects,
catch panics or retry user code. No new runtime storage or dynamic
dispatch is required; any collection output belongs to the caller.

### 12.3 Real consumer witnesses

In TODO's existing footer band, retain its divider, ordinary Flex hierarchy,
layout configuration, eight typed handles and actual projection. Replace the
deep outer tuple destructuring with a build closure returning one private
named FooterMounts value containing progress, completion, matches, status
and the four count handles. Use local ordinary tuple recipes where the
output is short and clear. The closure must permit independent construction
of leading group, spacer and trailing readouts without requiring its caller
to know their internal tuple shapes. Retain the existing application owner
and footer field semantics. Do not change data, input, commands or layout.

In Showcase's existing Gauges tab, migrate the complete System Gauges
content (the two Flex rows and all five Gauge instances), not a newly added
demo. Preserve the existing GroupBox content relation and ordinary outer
ScrollArea/GroupBox construction; no new composite role API is admitted
here. The first row constructs CPU, MEMORY and DISK I/O from the existing
gauge_specs slice using an ordinary Rust loop within build. The second row
constructs NETWORK and the existing bidirectional GPU gauge. Retain the
existing source metrics, exact configs, formatter, zones, spacing, flex
and original per-row sibling z_order values. Retain only the five
requested Gauge handles in the existing Screen's gauge collection.
A temporary capture of the actual content Flex for immediate GroupBox
wiring is permitted under HAL-407; do not retain it afterward.
Keep Gauge display-only and its existing set_value semantics. The ordinary
retained update loop uses checked HAL-407 access to the actual handles and
the existing paint-only effect. Do not alter the Gauge renderer, animation,
value generation or behavior of any other dashboard widgets. The existing
Screen clears/rebuilds its gauge collection on section changes; no new
tab caching or lifetime policy is implied.

### 12.4 Qualification

Qualify an external ordinary helper using a short-lived borrowed input,
nested build and tuples, a named owned result, a loop and a conditional
child, explicit z_order and capture in either builder order. Verify actual
membership, order, effects, and capture only where requested. Exercise a
returned closure error after a successful child, preserving established
siblings and retiring the exact candidate through ordinary removal.
Also exercise an explicitly handled failed child followed by a successful
child. The borrowed construction context must not escape in a successful
output; include a focused compile-failure witness.

Use the actual TODO footer tests and real native/Web completion/filter and
wrap behavior. Use the existing Showcase Gauge section, actual configured
five gauges, data updates and leaving/reentering the tab; retain the
existing update and rendering behavior and qualify the relevant native/Web
consumer paths. Measure no new mandatory per-frame graph or recipe work;
do not infer a benchmark result from this design. Preserve all prior
section 11 consumers and their tests. The new API is not a universal
dynamic collection engine or extension point for arbitrary composite
children. No changes to the Screen trait or specialized rendering are
authorized by this slice.

## 13. Closed composite construction: ListView - 2026-12-04

**Status: Binding, additive continuation of sections 11-12.**

### 13.1 Consumer need and existing owner

The actual TODO task table and Showcase List View tab both manually create
and connect the same ListView, ScrollArea, ListViewBody and ListViewFooter.
Both allocate an instance-local HorizontalScrollLink and horizontal freeze
flag, connect those to the same ListView and ScrollArea, and wire the body's
content role. The TODO path uses take_body_scroll_area; the Showcase path
constructs the equivalent unwired ScrollArea directly. TODO additionally
retains the body's identity for precise existing invalidation and geometry
observations.

This section removes repeated structural assembly from those consumers.
It does not replace ListView's configuration, provider, CMS/HTS, interaction
policy or resident editor implementation. HAL-192 and HAL-193 remain binding.
The narrow HAL-193 amendment admits this external construction adapter;
no additional trait implementation on ListView itself is authorized.

### 13.2 Public surface

In the existing halcyon::core::composition module add:

```rust
pub struct ListViewRecipe<S: DataSource + 'static> { /* private */ }
pub struct CapturedListViewRecipe<S: DataSource + 'static> { /* private */ }
pub struct ListViewMount<S: DataSource + 'static> { /* private */ }

pub fn list_view<S: DataSource + 'static>(
    list: ListView<S>,
) -> ListViewRecipe<S>;

impl<S: DataSource + 'static> ListViewRecipe<S> {
    pub fn with_horizontal_scrollbar(self, enabled: bool) -> Self;
    pub fn with_flex(self, params: FlexParams) -> Self;
    pub fn with_z_order(self, z_order: i16) -> Self;
    pub fn capture(self) -> CapturedListViewRecipe<S>;
}

impl<S: DataSource + 'static> CapturedListViewRecipe<S> {
    pub fn with_horizontal_scrollbar(self, enabled: bool) -> Self;
    pub fn with_flex(self, params: FlexParams) -> Self;
    pub fn with_z_order(self, z_order: i16) -> Self;
}

impl<S: DataSource + 'static> ListViewMount<S> {
    pub fn handle(&self) -> &WidgetHandle<ListView<S>>;
    pub fn body_node(&self, tree: &WidgetTree)
        -> Result<NodeId, WidgetAccessError>;
}
```

The structs' fields are private, not the comment-only structures above.
The recipes implement the existing sealed Mount contract, with Output = ()
for ListViewRecipe and Output = ListViewMount<S> for CapturedListViewRecipe.
They compose with existing tuples, build and both mount entry points.
A caller supplies an owned, configured, not-yet-assembled ListView, before
taking its body/footer or wiring its scroll link. Existing ordinary
ListView configuration methods are unchanged. The recipe owns assembly
of this instance's scroll link and freeze; a caller needing a different
existing externally managed assembly uses the unchanged direct path.

The horizontal scrollbar default is false, matching ScrollArea::new_unwired.
Vertical scrollbar behavior and all other scroll configuration retain the
existing default. Placement defaults and last-call semantics are those of
sections 11-12. There is no separate column descriptor, policy builder,
provider, collection representation or mandatory new configuration type.

### 13.3 Installation

Use the single existing sealed installation operation. Its phase/parent
checks precede tree mutation. During installation prepare one existing
HorizontalScrollLink and one Rc<Cell<bool>> initialized false. Attach
them to the supplied ListView through set_horizontal_scroll_link.
Obtain the ordinary unwired ScrollArea through take_body_scroll_area,
configure its horizontal scrollbar with the recipe's requested value,
and attach those same link/freeze values. Obtain the actual body and footer
through create_body_widget and create_footer_widget. These are preparation
operations on the unassembled widget, before inserting anything.

Use the existing recipe insertion primitive to install the configured
ListView root with its requested FlexParams and z_order. Install exactly
the existing ScrollArea as first direct child, ListViewBody as the sole
wired ScrollArea content, and ListViewFooter as second direct child.
Internal child placement retains the existing default None key/zero
z_order. Wire the actual ScrollArea to the installed body exactly once
through wire_content, before first layout. A zero-height footer remains
structural, as in both consumers. No dummy node, replacement, alternative
layout pass, new scroll link authority or separately mounted rows is
introduced.

The recipe does not implicitly call finalize_config. It consumes the
configuration as supplied. TODO retains its explicit finalize_config,
including default/persisted configuration behavior; Showcase retains
its existing configuration sequence. No configuration is replayed after
installation. Existing constructor/role-invariant panics retain their
contracts and are not converted into generic rollback.

For the uncaptured recipe no additional handle capture is required.
For the captured recipe, capture the actual host and actual ListViewBody
with HAL-407 after completing the required structure. Return ListViewMount
only when both captures succeed. On any returned capture error remove the
new root as a whole through existing remove_node, not a separately removed
sealed content child; propagate MountError::Access. An enclosing Flex
continues to own its existing candidate cleanup. No independent old
sibling or existing consumer resource is removed.

### 13.4 Retained interoperation

ListViewMount is an owned named construction result, not a mounted widget
or another lifetime/ownership system. It contains only the two existing
qualified handles. handle returns the host's typed identity for the normal
HAL-407 operations. body_node first validates the captured host via
resolve_widget, then validates and resolves the captured body through
the same existing authority. It is an immediate observation, never a
saved slot or permission to operate on an implicit successor. It supplies
the existing narrow body invalidation/geometry interoperation needed by
TODO. The body handle is private: no new body mutation, child-extension,
editor-access or row-factory capability follows from this result.
The actual closed structural relationship remains governed by HAL-192,
HAL-193 and HAL-154. Dropping ListViewMount does not remove its widgets.

A caller may also capture the ordinary ListView host independently through
HAL-407, regardless of how it was constructed. Recipe capture is only
construction convenience. This contract does not require every future
composite to expose a body or to have the same capture result.

### 13.5 Actual consumers and qualification

Migrate the complete existing ListView assembly in
examples/todo/views/tasks.rs and examples/showcase/tab_list_view.rs,
preserving every existing provider and configuration setting. TODO's
mount_task_list returns the named captured result and applies the
existing flexible root placement during mounting. Its Screen retains
ListViewMount<TaskSource> rather than separate raw root/body slots.
Use handle with read_widget for focus, confirmed sorting and selection
observations; update_widget for existing sort, refresh and contextual
row projection operations. Preserve the existing narrow body paint/layout
effects by resolving body_node immediately before the existing invalidation.
Do not invent unconditional host/subtree invalidation or change application
settlement, provider-confirmed order, context targets, drafts or inspection.
Adapt existing geometry/identity witnesses to resolve current handles.
Showcase uses the uncaptured recipe, retains no new handles for its list,
and keeps all six columns, pinned index, choice options and 10,000 rows.

Qualify ordinary composition of the actual closed ListView, exact root and
required-child topology, one shared link/freeze through existing behavior,
placement/defaults and opt-in capture. Exercise independent mounts, retired
captured result and body refusal after retirement/replacement. Reuse an
existing ListView fixture for actual finite-viewport realization, editor
residency and linked horizontal scrolling, including a bounded realization
witness on the actual 10,000-row Showcase source. Do not mount logical
records as generic recipe children. Do not change CMS/HTS, DataAdapter,
editing or rendering to make a qualification pass. Use existing relevant
ListView regressions and actual TODO and Showcase native/Web consumers:
TODO completion, priority/due editing, sort/filter, context and inspector;
Showcase pinned column, horizontal/vertical scrolling and Choice editing.
Check that actual changed mounts preserve existing behavior and bounded
realization. Distinguish tests, actual visible frames and physical input.
No new performance benchmark, live policy reconfiguration, arbitrary
cell/widget factories, general composite extension trait or full widget
migration is claimed or authorized by this slice.

## 14. Shared ordinary modal-frame recipe — 2026-12-05

**Status: Binding, additive closed construction family.** This section adds one recipe to the sealed vocabulary of sections 11-13. It does not open public specialized-recipe implementation or alter HAL-410 Screen lifecycle.

```rust
pub fn modal_frame<R: Mount>(
    title: impl Into<String>,
    body: R,
) -> ModalFrameRecipe<R>;
```

ModalFrameRecipe has private fields, implements Mount with Output = R::Output, and provides these consuming methods:

```rust
pub fn with_header_icon(self, icon: IconId) -> Self;
pub fn with_flex(self, params: FlexParams) -> Self;
```

It consumes the title and body recipe exactly once. Construction performs no installation, modal navigation, capture or focus assignment. Installation creates one private ordinary modal-frame Widget and installs the supplied single Mount root as its actual only direct child in the same WidgetTree. That private Widget measures and centers the shared card within its allocated viewport and measures/places the ordinary body beneath the shared heading. HAL-137 section M owns the common presentation.

Installation returns the body's exact owned Output after successful installation and wiring. It exposes no private-frame raw identity/handle, parallel state, subscription, new tree, public extension trait or replacement. The body may contain ordinary real widgets, Flex recipes and captured outputs. Their existing interaction, popup and lifetime owners remain unchanged.

While construction is admitted, the recipe supplies its complete one-member child order to existing WidgetTree::set_control_subtree_order with ControlSubtreePlacement::Main { z_index: 16 }. All frame-owned paint is strictly below that anchor. This is a closed complete child group under HAL-359, not a generic maximum-Z or per-leaf rewrite. Layout/paint cannot perform this tree mutation.

Wrong phase and missing-parent admission and MountError remain as section 11. If body installation fails, remove the newly constructed frame and all its candidate descendants before returning that original error; existing siblings remain untouched. No recovery from invariant panic, replay of installation or restoration of arbitrary on_mount side effects is promised. The private newly-created one-child order admission is a checked internal construction invariant, not an expected consumer failure or a new public error. A concise informative NOTE may explain that invariant beside its expect.

Removing the installed frame through the existing structural owner retires all body handles normally. Dropping outputs does not unmount the frame. The frame does not itself open/close a modal, trap or restore focus, handle Escape/outside dismissal, own actions, or acquire input capture. An ordinary caller still opens a Screen using the existing modal owner.

The required consumer is TODO NewTask: preserve its typed Name/Project binder, validation, real input controls, initial Name focus, Cancel/Create actions and modal lifetime while replacing its old spacer/placeholder Panel appearance with this recipe. Required tests cover nested output identity, real child placement/order, candidate cleanup and retirement, with same-unit tests after production declarations.

## 15. Closed TreeView construction

**Status: Binding, additive construction adapter.**

The ordinary TODO project view supplies a configured TreeView but currently
manages its required ScrollArea, body, footer, shared scroll link and content
wiring. The consumed construction API owns this fixed assembly through
tree_view(TreeView), alongside the existing list_view recipe. The supplied
TreeView retains all hierarchy, column, expansion, selection and substrate
configuration. This section adopts only construction of that actual widget,
not deferred designs in HAL-259 or HAL-337.

The existing composition module exposes TreeViewRecipe and
CapturedTreeViewRecipe with private fields. tree_view returns the uncaptured
recipe. Both support consuming with_horizontal_scrollbar(bool),
with_flex(FlexParams) and with_z_order(i16); capture on the uncaptured recipe
selects the captured recipe. They use the existing sealed Mount contract,
returning () and WidgetHandle<TreeView> respectively. Horizontal scrollbar
defaults to false. Other placement and last-call rules match existing recipes.
The caller supplies an unassembled TreeView before taking its body/footer.

At the existing structural mounting boundary, after shared phase and parent
validation, use the supplied TreeView's current horizontal link and freeze.
Create one ordinary unwired ScrollArea with those same values, the authored
horizontal scrollbar setting and content-owned vertical translation. Obtain
the ordinary body and footer once. Insert the supplied TreeView, then its
ScrollArea as first direct child, the body as sole ScrollArea content, and
the footer as second direct child. Internal placement retains default
FlexParams and zero z-order. Wire the body exactly once before first Layout.
Do not clone or reconstruct the configured TreeView, mint another substrate,
replay configuration, add a node or create another scroll authority.

Capture only the actual root after complete assembly when requested. A
returned capture error retires the new root and its entire candidate subtree
through the existing removal owner; propagate MountError::Access and preserve
existing siblings. Construction invariant panics keep their current contracts.
The output retains identity only; dropping it does not remove any widget.
Legacy direct construction remains supported and the body/footer acquire no
new public extension capability.


### 15.1 Capture the mounted TreeView body

**Status: Binding, additive retained interoperation (2026-12-07).**

The Showcase HF Data tab refreshes live TreeView values and invalidates the
body's paint without invalidating layout or the other roles. It currently
assembles and wires the closed tree just to keep the body's identity. Bind the
same narrow interoperation as the ListView mount result in section 13.4. The
existing tree_view recipe and capture() remain unchanged for their callers.

In halcyon::core::composition, TreeViewRecipe::capture_with_body(self) returns
CapturedTreeViewMountRecipe. This recipe implements the existing sealed Mount
contract with Output = TreeViewMount and offers the same consuming
with_horizontal_scrollbar(bool), with_flex(FlexParams), and with_z_order(i16)
methods, defaults and precedence as CapturedTreeViewRecipe.

TreeViewMount has private WidgetHandle<TreeView> and
WidgetHandle<TreeViewBody> fields. Its public operations are
handle(&self) -> &WidgetHandle<TreeView> and
body_node(&self, tree: &WidgetTree) -> Result<NodeId, WidgetAccessError>.
body_node validates the original host first, then the original body. The
returned slot is an immediate observation for existing narrow
invalidation/geometry operations; it is not retained or used across structural
changes. It never searches the current topology or substitutes a successor.
The result owns neither widget and exposes no body mutation, child-extension,
editor-access or rewiring capability.

All three recipe outputs use the same section 15 installation. Only
capture_with_body captures both actual typed mounts, after complete assembly
and wiring. A returned capture error removes the single newly installed
subtree through the existing removal owner and propagates MountError::Access;
unrelated mounts and siblings remain. The uncaptured recipe and capture()
retain their existing unit and host-only outputs and do not capture the body.
No change to the sealed topology, source, scrolling, selection, layout or
paint behaviours is admitted.

Qualify independent captures, placement, exact host/body role binding, and
refusal after retirement/reuse, while retaining the existing tree recipe
coverage. Qualify the actual Showcase HF Data tab using the named TreeView
and ListView mount results and checked typed projections. Live data updates
must preserve the configuration and retain paint-only effects at their
existing targets. The native output must continue to show both live tables
and the status readouts before and after a tab remount. Build the unchanged
shared browser entry against the same source.


## 16. Closed PropertyEditor construction

**Status: Binding, additive construction adapter (2026-12-07).**

HAL-260A owns the existing PropertyEditor shape, data sovereignty and editing
lifecycle. Both the Showcase Property Editor tab and Workbench Inspector
configure an ordinary PropertyEditor but have to assemble its ScrollArea and
body and wire the content themselves. Provide the same consumed construction
boundary already used for ListView and TreeView without changing the widget's
data or editor contracts.

In halcyon::core::composition, property_editor(editor: PropertyEditor)
returns PropertyEditorRecipe. PropertyEditorRecipe and
CapturedPropertyEditorRecipe have private fields and implement the existing
sealed Mount contract with Output = () and WidgetHandle<PropertyEditor>,
respectively. Both offer consuming with_horizontal_scrollbar(bool),
with_flex(FlexParams) and with_z_order(i16), with the ordinary defaults
(false, no flex override and zero z-order) and last-setting precedence.
PropertyEditorRecipe::capture(self) selects the captured output while
retaining its placement and scroll configuration.

The caller supplies the configured, unassembled PropertyEditor, before
creating its body or taking its footer. After the ordinary shared phase and
parent checks, obtain its actual PropertyEditorBody through the existing
owner. Use one ordinary ScrollArea::new_unwired with the authored horizontal
scrollbar option and other ScrollArea behavior unchanged. Insert the supplied
PropertyEditor at the requested parent and placement, its ScrollArea as first
direct child, and its body as the sole content of that ScrollArea. Wire the
actual body once before first Layout using the existing owner and seal. Do
not add horizontal link/freeze settings or change vertical translation.

The optional PropertyEditorFooter is governed by the editor's existing
configured footer height. If that height is positive at construction, take
the ordinary footer once and install it as second direct child of the host.
If the predicate is false, install no footer. Use the existing owner state
and the same positive-height predicate as its layout. The recipe neither
overrides that height nor adds another footer switch. Internal children use
default flex and zero z-order. Subsequent use of existing presentation
setters does not add, remove or rewire a role. Direct assembly, including its
existing optional-footer choices, remains supported.

Both outputs use one private installation. Only capture() returns the actual
host's identity after complete wiring, under HAL-407. A returned capture
error removes the new candidate subtree through the existing removal owner,
propagates MountError::Access, and preserves unrelated mounts and siblings.
The ordinary phase and parent refusals run before any role construction;
existing construction-invariant panics retain their contracts. Dropping the
output leaves the widgets mounted and never retargets a retired handle.

No new body, footer, editor, data-source, layout or rewiring capability is
exposed. Move the same configured host, retaining its data source, owned or
shared substrate, columns, policy and footer settings. Preserve selection,
disclosure, editing/permission and invalidation/settlement on their current
owners. Qualify exact roles, both footer cases, placement and capture
retirement. Qualify both actual Showcase consumers, including live ordinary
editing on the Property Editor tab and the captured root at the existing
Workbench split boundary. The unchanged shared browser entry must compile
against the same source.


## 17. Closed Console construction

**Status: Binding, additive construction adapter (2026-12-07).**

The Showcase Console currently installs its configured Console and body by
hand, wires ScrollArea content, and informs the Console of its own scroll
child. It also retains a raw widget-tree slot just to append ordinary log
lines. Provide the same consumed assembly and checked host projection as
for the other closed widgets. The existing Console owns text, scrolling,
interactions, and its layout effects. This addition does not adopt the
draft HAL-305 or change the verified behavior guards in HAL-344.

In halcyon::core::composition, console(value: Console) returns ConsoleRecipe.
ConsoleRecipe and CapturedConsoleRecipe have private fields and implement
the existing sealed Mount contract, with Output = () and
WidgetHandle<Console> respectively. Both offer consuming with_flex(FlexParams)
and with_z_order(i16), with the ordinary defaults of no flex override and
zero z-order, and last-setting precedence. ConsoleRecipe::capture(self)
selects the captured host output while retaining placement.

Supply the original configured, unassembled Console. After ordinary
shared phase and parent checks, obtain its ConsoleBody via create_body and
create one ordinary ScrollArea::new_unwired. Enable its horizontal
scrollbar only for the existing ConsoleOverflowMode::HorizontalScroll.
ConsoleOverflowMode::Wrap keeps vertical scrolling only. Consult the Console
configuration through its owner. No second overflow or scrollbar policy is
added to the recipe. Keep the existing vertical scrollbar, ordinary
ScrollArea translation and other defaults.

Install the Console itself under the supplied parent. Install its
ScrollArea as first and only direct child and ConsoleBody as the sole
content of that ScrollArea, using internal default flex and zero z-order.
Wire the real body as content once and connect the installed scroll child
through the existing Console::set_scroll_area once, within the same
structural mount and before first Layout. Keep ScrollArea's existing seal.
Do not expose body or scroll handles, add a new binding capability, or
change legacy direct construction, existing setters or lifecycle contracts.

Both outputs use one private installation. Only capture() returns the
actual host handle after complete wiring, under HAL-407. A returned capture
error retires the new candidate subtree through the existing removal owner,
propagates MountError::Access, and preserves unrelated mounts and siblings.
The ordinary phase and parent refusals run before any role construction.
Dropping the result leaves the widgets mounted and cannot retarget a
retired handle.

The recipe retains the supplied Console's buffer, overflow mode, policy,
optional channel and presentation settings. In the actual Showcase, append
the existing generated line through a checked Console host update and keep
the existing host layout invalidation. Do not introduce a channel, scheduling,
new source, or effect policy for Showcase. Preserve following the tail,
manual scroll and review snapshot, resume, selection, wrapping, ANSI and
all renderer and event behavior. Qualify both scroll modes, placement,
checked identity and retirement, and the real native live/review/resume and
remount path. Build the unchanged shared browser entry against the same
source.


## 18. Closed single-content GroupBox construction

**Status: Binding, additive construction adapter (2026-12-07).**

The default Showcase Inputs and Controls tab repeats the same operation
eleven times. It mounts a temporary GroupBox with a guessed content ID,
installs its real content Flex, and replaces the GroupBox. The normal
one-content GroupBox already owns the desired caption, layout, and
propagation of the child LayoutResult content extent. GroupBox::empty
with children left unbound takes the separate runtime stacking path.
Switching to that path would not preserve the one-content contract.

### 18.1 Public surface

In the existing halcyon::core::composition module:

```rust
pub struct GroupBoxMountRecipe<R: Mount> { /* private fields */ }

pub fn group_box<R: Mount>(
    label: impl Into<String>,
    content: R,
) -> GroupBoxMountRecipe<R>;

impl<R: Mount> GroupBoxMountRecipe<R> {
    pub fn with_padding(self, padding: f32) -> Self;
    pub fn with_label_size(self, size: f32) -> Self;
    pub fn with_flex(self, params: FlexParams) -> Self;
    pub fn with_z_order(self, z_order: i16) -> Self;
}
```

GroupBoxMountRecipe implements the existing sealed Mount contract with
Output = R::Output. The title and content recipe are consumed by value.
There is no type-erased collection, generic third-party host protocol,
implicit GroupBox capture, or separate owned content identity. The
padding and label-size options use the existing GroupBox builders and
their semantics. Their default is no override. Outer flex and z-order
use the usual defaults (no flex override and zero z-order) and the
last-setting precedence of the existing recipes.

### 18.2 Installation and ownership

After the shared phase and immediate parent checks, install one real
ordinary GroupBox under the supplied parent. It has no published content
during this synchronous construction. Install the supplied single
Mount root as its direct child using the existing private installer.
Bind that actual root as the installed GroupBox's existing explicit
content once, before first Layout and before returning the content
recipe's exact owned output. The private lowering uses GroupBox's
existing content relation. Do not mount a fake node, replace the
GroupBox, discover a first child by scanning, or leave this GroupBox in
the runtime stacking path. There is no new public wiring operation,
sealing policy, or mutation phase. The existing GroupBox constructors,
explicit-content and runtime stacking behaviors, layout and paint
remain unchanged. Existing ScrollArea content ownership is unaffected.

If content installation returns Err, remove only the newly installed
GroupBox and its still-installed candidate descendants and return the
original error. Existing sibling mounts remain. The ordinary section 11
phase, parent, published-output and retirement rules apply. Removing
the GroupBox retires body handles through ordinary subtree removal.
Dropping the result does not unmount the group. No rollback of arbitrary
external side effects or recovery from invariant panic is promised.

### 18.3 Real consumer and proof

Convert all eleven existing group shells in Showcase Inputs and Controls.
Keep their exact title, one actual content Flex, placement, 6.0 padding,
13.0 legend size, contents, UI behaviors and construction order. Use the
original body Flex configuration of each group. The consumer may capture
its body Flex and resolve it only as an immediate mount-phase parent for
the existing control-construction code. Do not retain those captures in
the screen, alter the outer form scroll owner, rewrite the controls or
change their focus, data, geometry or responsive column policy.

Qualify the actual explicit content relationship, root configuration
and placement, exact content output identity and lifetime, returned-error
cleanup and ambient sibling preservation. Qualify the mounted form at
a real side-by-side width and a below-breakpoint width with the same
content ownership and interaction behavior. Use the existing native
Showcase section and build the shared WASM example from the same
source. No other consumer migration or visual change is admitted here.


## 19. Closed ordinary vertical ScrollArea construction

**Status: Binding, additive construction adapter (2026-12-07).**

Showcase Inputs and Controls and Overlays and Windows both mount a
temporary ScrollArea with a guessed content ID, insert their actual
content Flex and replace the ScrollArea. Both use the same ordinary
vertically scrolling configuration. Let one consumed recipe install
that actual ScrollArea and its content together without changing
HAL-154's required content owner or first-layout seal.

### 19.1 Public surface

In the existing halcyon::core::composition module:

```rust
pub struct ScrollAreaMountRecipe<R: Mount> { /* private fields */ }

pub fn scroll_area<R: Mount>(content: R) -> ScrollAreaMountRecipe<R>;

impl<R: Mount> ScrollAreaMountRecipe<R> {
    pub fn with_flex(self, params: FlexParams) -> Self;
    pub fn with_z_order(self, z_order: i16) -> Self;
}
```

ScrollAreaMountRecipe implements the existing sealed Mount contract
with Output = R::Output. The content recipe is consumed by value.
The only outer overrides are the existing flex and sibling z-order,
with unchanged defaults of no flex override and zero z-order and the
last-setting precedence of the other placement builders.

### 19.2 Installation and ownership

After the existing phase and immediate parent checks, install one
ordinary ScrollArea::new_unwired under the supplied parent. Use its
unchanged defaults for the vertical scrollbar, disabled horizontal
scrollbar, normal content translation and all other policies. This
adapter is for ordinary vertical content only. It adds no
viewport, scrollbar, link, anchoring, retained update or geometry
configuration. Other constructors and specialized widget assemblies
remain unchanged.

Install the supplied single Mount root as its direct content child
using the existing private installer. Bind that actual node with
the installed ScrollArea's existing wire_content exactly once in this
structural mount and before first Layout. Return the content recipe's
exact owned output afterward. Do not mount a placeholder, replace the
ScrollArea, scan for a first child, expose a ScrollArea capture, use
standalone empty mode, introduce another layout or alter the existing
first-layout seal and HAL-154 lifetime. The content recipe keeps
its own configured placement and descendants.

If content installation returns Err, remove only the newly installed
ScrollArea and its still-installed candidate descendants and return
the original error. Existing sibling mounts remain. The ordinary
section 11 phase, parent, publication and retirement rules apply.
Removing the ScrollArea retires its descendant handles through normal
subtree removal. Dropping the output does not unmount the ScrollArea.
No rollback of arbitrary external side effects or recovery from
invariant panic is promised.

### 19.3 Real consumers and proof

Convert only the existing outer form scroll wrapper of Showcase's
Inputs and Controls and the existing outer page scroll wrapper of
Showcase's Overlays and Windows. Keep their exact single content Flex,
existing placement, padding and spacing, scroll behavior, descendant
geometry, interaction and responsiveness. The consumers may capture
the body Flex temporarily and resolve it only as an immediate mount
parent for the existing sub-builders. No retained handles in the
screen, other layout rewrites, restyling or changes to the Toolbar,
the controls or other tabs are admitted.

Qualify actual direct content binding, preserved axis and outer
placement, exact owned content output and retirement. Qualify
failures with a previously installed sibling intact and verify that
the mounted scroll host keeps the ordinary HAL-154 first-layout
seal. Exercise normal viewport resize and scrolling through the
actual consumers with ordinary native input. Build the unchanged
shared browser entry against the same source.


## 20. Single-content GroupBox background override

**Status: Binding, additive construction option (2026-12-07).**

The single-content GroupBox adapter in section 18 also admits the
existing GroupBox background override. Showcase Gauges and the Workbench
transform wall already use this override on their one-content groups.
It shall be possible to preserve the same configured GroupBox when
adopting the adapter.

In halcyon::core::composition, add this builder to the existing type:

```rust
impl<R: Mount> GroupBoxMountRecipe<R> {
    pub fn with_background(self, color: crate::core::paint::Color) -> Self;
}
```

The default is no background override. Repeated settings use the last
supplied value. Lower a present value through GroupBox::with_background
on the prospective group before installation. This has exactly the
existing widget meaning, including its existing theme and paint path.
Do not add color conversion, a new style owner, a theme field, an
implicit capture, or a post-mount mutation. Section 18 still governs
all content binding, output, failure and lifetime behavior.

The additional real consumers are only the four existing Gauges groups
and seven existing Workbench transform-wall groups. Preserve each final
title, background value, explicit body, child order, placement and
layout. Preserve all remaining control construction and behavior.
Qualify both default and repeated override settings through the ordinary
composition surface, and verify the actual assembled groups and their
unchanged appearance and interaction through these Showcase consumers.


## 21. Closed explicit-child Button construction

**Status: Binding, additive construction adapter (2026-12-07).**

The Showcase Inputs and Controls command row currently mounts each
Button with a guessed child ID and replaces it after adding its Label.
Replacing the Label path with Button::with_text is not an equivalent
lowering. The unstyled standalone text path has a 40-logical-unit
minimum caption width. Preserve the existing explicit child, measured
caption and normal Button interaction contract.

In halcyon::core::composition:

```rust
pub struct ButtonMountRecipe<R: Mount> { /* private fields */ }

pub fn button<R: Mount>(caption: R) -> ButtonMountRecipe<R>;

impl<R: Mount> ButtonMountRecipe<R> {
    pub fn on_click<F: FnMut() + 'static>(self, callback: F) -> Self;
    pub fn with_flex(self, params: FlexParams) -> Self;
    pub fn with_z_order(self, z_order: i16) -> Self;
}
```

The recipe owns its caption and an ordinary prospective Button. It
implements the existing sealed Mount contract with Output = R::Output.
A configured callback uses the existing Button::on_click policy, with
no callback by default and the last setting taking precedence. Outer
placement has the usual defaults and setting precedence.

At the ordinary section 11 structural boundary, install one real
ordinary Button under the supplied parent. It has no published child
during this synchronous installation. Install the caption recipe's
single root as its direct child and bind the actual installed root as
the Button's existing explicit child once, before first Layout and
before returning the caption's exact owned output. The private
initializer differs from Button::new only by its as-yet unbound child.
Do not install a dummy widget or node, replace the installed Button,
scan to discover content, use the standalone text path, or expose a
new public wiring or host capture. Preserve both existing public
constructors and the Button's normal measurement, material, paint,
focus and HAL-112 callback routing.

On returned content error remove only the candidate Button and its
remaining installed descendants. Apply the existing section 11 phase,
ownership, publication and retirement rules. No alternate input path
or recovery from arbitrary panics is introduced.

Migrate only Stage, Apply and Rollback in the existing Showcase
Inputs and Controls command row. Retain the same TooltipHost at each
position, ordinary child Label, text, callback, placement, material,
measurements and keyboard/pointer behavior. Verify both the real
mounted relationship and ordinary routed activation, including the
existing command-button geometry and focus witness and a normal
native Showcase session. Compile the shared browser entry from the
same source. Do not change any other button consumers.


## 22. Closed two-pane SplitPane construction

**Status: Binding, additive construction adapter (2026-12-07).** The
Workbench Navigator and Workspace contain four nested ordinary SplitPanes.
Each existing caller has to guess panel IDs and replace the SplitPane
after installing its panes. A construction adapter owns these two
structural roles without changing either panel, divider behavior, or
the existing SplitPane and Screen APIs. HAL-267's adopted sections
16–18 retain authority over interaction, layout and retained placement.

In `halcyon::core::composition`:

```rust
pub struct SplitPaneRecipe<L: Mount, R: Mount> { /* private fields */ }
pub struct CapturedSplitPaneRecipe<L: Mount, R: Mount> { /* private fields */ }

pub fn split_pane<L: Mount, R: Mount>(
    axis: Axis,
    leading: L,
    trailing: R,
) -> SplitPaneRecipe<L, R>;

impl<L: Mount, R: Mount> SplitPaneRecipe<L, R> {
    pub fn initial_ratio(self, ratio: f32) -> Self;
    pub fn leading_min(self, min: f32) -> Self;
    pub fn trailing_min(self, min: f32) -> Self;
    pub fn with_interaction_policy(self, policy: SplitPaneInteractionPolicy) -> Self;
    pub fn with_compact_gutter(self, compact: bool) -> Self;
    pub fn on_ratio_changed<F: FnMut(f32) + 'static>(self, callback: F) -> Self;
    pub fn with_flex(self, params: FlexParams) -> Self;
    pub fn with_z_order(self, z_order: i16) -> Self;
    pub fn capture(self) -> CapturedSplitPaneRecipe<L, R>;
}

impl<L: Mount, R: Mount> CapturedSplitPaneRecipe<L, R> {
    pub fn with_flex(self, params: FlexParams) -> Self;
    pub fn with_z_order(self, z_order: i16) -> Self;
}
```

Axis is the existing layout Axis. The default SplitPane for Horizontal
is the ordinary expanded Right constructor, and for Vertical the ordinary
expanded Bottom constructor. The recipe owns both inputs and its authored
configuration. Use the existing constructor, setters, callback ownership
and normalization. Unspecified settings preserve ordinary defaults;
the last authored setting wins. Placement applies the ordinary flex and
z-order to the host in its parent. Panel recipes retain their own placement.

Both types implement the existing sealed Mount contract.
The uncaptured Output is (L::Output, R::Output).
The captured Output is (WidgetHandle<SplitPane>, (L::Output, R::Output)).
The host handle is obtained through the existing checked capture only after
both panels succeed. Nothing is implicitly captured or installed when
building a recipe. Outputs do not own mounted Widgets.

**INV-408-SPLIT-ROOTS.** At the section 11 structural boundary, WidgetTree
reserves two distinct slots from its existing node allocator for the
actual direct roots. Each reserved slot is a private, same-tree, single-use
construction value. It is not a live widget, TreeWidgetId or concrete mount;
it does not publish an index/parent link, allocate liveness storage, or
enter Layout/Paint/Input. Create one ordinary SplitPane with those exact
addresses. The sealed insertion context carries an optional explicit
reserved root to the ordinary child insertion path. It installs each
panel's real root in its supplied slot, leading then trailing. Captured
wrappers forward the same slot; children of a panel use normal placement
unless independently assigned a split's own root slot. The ordinary
insertion remains the only owner of node publication, registration,
on_mount and generation. No global or tree-wide implicit reservation,
extra widget, guessed ID, sibling search, reparenting or replacement is
introduced. No protocol promises numeric node ordering.

**INV-408-SPLIT-BOUNDARY.** Both returned roots must be the exact distinct
direct children, in original order, before returning output. Required
roles already have their final owner-allocated addresses and are never
rewired. The private synchronous installation cannot participate in
Layout/Paint/Input before the roles are installed. This adds no deferred
structural field or exception to HAL-154. Existing constructors and public
leading/trailing fields remain source-compatible; this adapter gives no
new role mutation authority. Preserve the existing HAL-087/HAL-407
identity and lifetime semantics.

**INV-408-SPLIT-FAILURE.** Preserve section 11 phase and parent refusal
before allocation. On any returned panel error, ordinary removal retires
the candidate SplitPane and every installed candidate descendant.
Return the original error unchanged. Return any unconsumed slots to
the same allocator exactly once without publishing a removal. A used
slot is retired only by the ordinary remove path. No recovery from
invariant panics or rollback of arbitrary external widget side effects.
Pre-existing siblings and their concrete mounts remain intact.

Migrate the four existing Workbench splits as one nested use. Preserve
their orientation, ratios, minimums, visible divider policy, role and
sibling order, genuine TreeView, preset ListView, Pipeline and Inspector,
transform wall, toolbar, scrolling and edits. The sealed API is reusable
with other ordinary single-root Mount recipes; no other existing
consumer or runtime interaction is migrated. Verify ordinary geometry,
nested binding, captured outputs and retirement, failure cleanup and
slot reuse, and the actual Workbench at native runtime. Compile the
ordinary shared Web entry.


## 23. Opt-in horizontal scrolling for closed ScrollArea construction

**Status: Binding, additive construction option (2026-12-07).** The
standalone SplitPane example's wide list uses ordinary ScrollArea horizontal
scrolling in addition to its default vertical scrolling. Section 19's
vertical-only construction adapter cannot currently express that existing
configuration. Extend that same adapter with this one option. Sections
19.1 and 19.2's original vertical-only limit is superseded only for the
explicit horizontal scrollbar setting below. The default and all other
limits remain.

In the existing `halcyon::core::composition` module:

```rust
impl<R: Mount> ScrollAreaMountRecipe<R> {
    pub fn with_horizontal_scrollbar(self, enabled: bool) -> Self;
}
```

The last setting wins, with false as the default. Apply it to the actual
configured ScrollArea through its existing `enable_horizontal_scrollbar`
builder before ordinary insertion. It enables the existing horizontal
overflow/scrollbar policy when true; it does not force the bar to be
visible. Vertical scrolling remains enabled in both cases. There is no
added viewport, vertical-disable, link, toolbar or sizing policy. Section
19's content-root wiring, phase and failure rules, placement, returned
content output and retirement all remain, as do the lower-level ScrollArea
constructors and APIs.

Adopt the existing Button, ScrollArea and SplitPane recipes in the complete
standalone SplitPane example. Mount the original two splits, original
buttons and scroll body roles once with their real children. Only the
wide bottom-left list enables horizontal scrolling. The existing top
and inspector remain vertically scrolling. Capture the outer SplitPane
only for the existing placement commands, which retain their current
settlement, child identity and collapse behavior under HAL-267 section 18.
No interaction, appearance, widget/renderer owner, or other consumer
changes. Qualify vertical default, horizontal opt-in/opt-out and their
exact ordinary content roles. Exercise the demo's actual split resizing,
wide-list scrolling and retained inspector placement and content on
native. The browser check, if run, qualifies compilation of the library
through the existing shared entry, not a new browser demo.

## 24. Checked replacement in an ordinary single-child Flex

**Status: Binding, additive composition operation (2026-12-08).** An
independently authored DocumentEditor in the Composition example already
uses a retained, ordinary Flex to present one editable or published text
child. Its schema transition needs ordinary candidate protection and
retirement without exposing raw tree topology to the application. This is
a structural operation alongside `mount`, not state-only widget update.

In the existing `halcyon::core::composition` module:

```rust
#[derive(Debug, PartialEq, Eq)]
pub enum ReplaceError {
    Access(WidgetAccessError),
    InvalidSlot,
    Mount(MountError),
}

pub fn replace_single_child<P: Widget, W: Widget, R: Mount>(
    tree: &mut WidgetTree,
    owner: &WidgetHandle<P>,
    slot: &WidgetHandle<Flex>,
    previous: &WidgetHandle<W>,
    recipe: R,
) -> Result<R::Output, ReplaceError>;
```

`ReplaceError` implements Display and Error. Access reports a checked
handle refusal, InvalidSlot an inconsistent immediate owner, slot or
child relationship, and Mount the original admission or installation
refusal. Wrapped errors remain available through Error::source.

The caller is the legitimate existing structural owner, for example in
Screen post-route settlement. This function confers no additional phase,
interaction-domain or window ownership. Refuse Layout and Paint before
resolution or installation, as Mount(WrongPhase). Otherwise resolve the
owner, slot and previous handles in that order through HAL-407. The slot
must be a direct child of the owner and previous its one and only direct
child. A failed validation does not start installation. This admits an
ordinary Flex child slot, not rewriting any required wired role of a
surviving composite, nor replacing a Screen or tree root.

Consume the existing sealed recipe through ordinary installation beneath
the qualified slot while the old child remains mounted. The private
installed root identifies the candidate independently of whether capture
was requested. Existing recipe cleanup owns any installation failure.
Before retiring the old child, requalify the same handles and require the
same slot with exactly its old child followed by the installed candidate
as direct children. On a returned qualification failure, retire only
this candidate through ordinary removal and return the actual refusal.
On success, retire the previous subtree once through ordinary removal
and return the installed recipe's unchanged owned Output.

The existing owner, slot and unrelated mounts keep their identities.
The previous subtree's handles retire on success, including replacement
by the same Rust type. On failure it remains mounted and no candidate
subtree remains. A captured successor owns fresh handle metadata. The
recipe's placement remains authoritative, and no widget-local focus,
state or identity is transferred by this operation. Ordinary invalidation
and retirement bookkeeping still apply. This is not a rollback of
arbitrary application side effects, an invariant panic recovery policy,
or a relaxation of required-role sealing.

Keep application schema, draft and revision semantics in the existing
Composition owners. Its live editable-to-published transition uses this
operation after routing and keeps its existing field-slot refusal.
Qualify refusal before installation, partial installation cleanup,
success with retained owner and peers, and ordinary old-mount retirement.
Exercise the existing native two-window publication through presentation
in the inactive primary without input in that window.

## 25. Application-typed failure in a scoped Flex mount

**Status: Binding, additive composition operation (2026-12-08).** The
independent DocumentEditor must be able to fail service admission after
its real candidate and an actual child exist. The existing scoped
construction can roll back its own MountError, but the application must
not translate a service refusal into a fake tree error or manually
remove the candidate to preserve its typed error.

In the existing `halcyon::core::composition` module:

```rust
pub fn try_mount_flex<O, E>(
    tree: &mut WidgetTree,
    parent: NodeId,
    layout: Flex,
    body: impl FnOnce(&mut MountScope<'_>, WidgetHandle<Flex>) -> Result<O, E>,
) -> Result<O, E>
where
    E: From<MountError>;

impl MountScope<'_> {
    pub fn try_mount_flex<O, E>(
        &mut self,
        layout: Flex,
        body: impl FnOnce(&mut MountScope<'_>, WidgetHandle<Flex>) -> Result<O, E>,
    ) -> Result<O, E>
    where
        E: From<MountError>;
}
```

This is a construction entry for an ordinary configured Flex with the
existing default placement, not another tree, role-rebinding operation,
registry or phase capability. As with `mount`, refuse Layout/Paint
first and an absent parent second, before invoking the body. The caller
still owns the lawful structural phase. Use ordinary captured Flex
installation and its real candidate root. Convert an admission or
capture refusal through `E::from` without invoking the body.

After successful installation and capture, invoke the body once and
synchronously with the same temporary child-only MountScope as in
section 12 and the owned typed root handle. Section 12's construction
source restriction is extended only to this entry. The nested method
delegates to the same entry using its actual scoped parent. There is
no tree access, scope escape, second installer, lifetime extension,
new required-role policy, implicit capture of children or future
re-execution. Child recipes and errors retain their ordinary meaning.

Return the body's owned output unchanged on success. On a returned
body error, remove the actual candidate root and its remaining
descendants once through ordinary removal and return that same `E`.
A nested refusal may be handled by its caller; then only that candidate
is removed. Propagating the refusal also removes the enclosing failed
candidate. Do not publish a candidate prematurely. Application-owned
sessions and external effects retain their existing owners; this
operation does not compensate them, catch panics or undo arbitrary
effects.

Use this operation at both the ordinary DocumentEditor root and its
actual Summary child before the existing document service accepts or
refuses. Preserve every final child role, order, appearance, publication
and action binding. Remove the temporary opening Label and manual tree
cleanup from the normal constructor while retaining application-owned
session compensation on later construction failure. Qualify through
real nested typed refusal, a successful nested construction with least
scope, pre-body admission refusal, and the original SRW failure and
recovery with established peers intact.

## 26. Application-typed Flex construction beneath a live Flex handle

**Status: Binding, additive composition operation (2026-12-08).** The separate
Composition host already captures the ordinary Flex inside its ScrollArea.
Adding and reopening independently constructed children in that existing
container must not require the consumer to translate the parent handle into
a recyclable NodeId or manufacture a screen construction context.

In the existing `halcyon::core::composition` module:

```rust
pub fn try_mount_flex_under<O, E>(
    tree: &mut WidgetTree,
    parent: &WidgetHandle<Flex>,
    layout: Flex,
    body: impl FnOnce(&mut MountScope<'_>, WidgetHandle<Flex>) -> Result<O, E>,
) -> Result<O, E>
where
    E: From<MountError> + From<WidgetAccessError>;
```

Refuse Layout or Paint first, reporting the existing `MountError::WrongPhase`
through `E::from`. Then resolve the exact parent handle through HAL-407 on
this tree and convert any actual access refusal through `E::from`. A
foreign, retired, replaced or unavailable parent never creates a candidate
or invokes the body. No successor occupying a recycled node slot is admitted
through the original handle. The caller still owns the lawful structural
boundary and the ordinary dynamic child placement. A handle confers no
extra frame phase, interaction-domain, window or required-role authority.

Reuse section 25's ordinary captured Flex installation, synchronous limited
MountScope, candidate removal and return behavior on the checked direct
parent. The parent and all pre-existing children remain in place. Do not
replace an existing child, expose a NodeId, publish an unqualified candidate,
or grant arbitrary tree access from the body. The caller's successful owned
output or returned application error is preserved unchanged. Ordinary tree
removal owns only the failed candidate subtree. The framework never retires
an application resource, compensates an external effect or catches a panic.
The existing NodeId entry and nested scope entry retain their contracts.

Use this entry for the current Composition host's initial and later dynamic
editor and readout construction, including the existing unavailable-service
witness. Preserve the existing editor constructor's callers by retaining its
NodeId entry and using the same body in its checked-parent entry. A failed
parent qualification must not enter the application service for either
component. Keep app-owned compensation, action binding, attach, publication,
retirement and draft/session semantics with their existing owners.

Qualify phase precedence, wrong-tree and retired/recycled-parent refusal
before the body, normal child mounting beneath a live existing parent and
returned-error cleanup with the parent and established peers still resident.
Exercise the real host's Add, Remove, Reopen and service-refusal path without
recreating the Screen or the ScrollArea content. No new input or visual policy.

## 27. Checked removal of an ordinary mounted Flex subtree

**Status: Binding, additive composition operation (2026-12-08).** Composition's
ordinary mounted subtree owners already retain the concrete Flex handles they
need for construction and projection. Retiring one of those subtrees must not
require resolving a transient NodeId at the consumer, or lose mutation-phase
admission by treating a structural change as a read.

In the existing `halcyon::core::composition` module:

```rust
pub fn remove_mounted_flex(
    tree: &mut WidgetTree,
    root: &WidgetHandle<Flex>,
) -> Result<(), WidgetAccessError>;
```

The ordinary structural owner may call this operation for its mounted Flex
subtree at its existing lawful structural boundary. Use HAL-407's checked
mutation resolution. Layout or Paint returns `WrongPhase` first. Otherwise
validate the supplied exact concrete mount against this tree and propagate
the existing access result unchanged, including a foreign tree, retired mount
or a temporarily unavailable mount. A handle for a retired mount cannot
remove a new widget in a reused slot. An access refusal cannot change the
tree or run unmount behavior.

After successful access, use the existing WidgetTree removal operation once
on the admitted concrete node. It owns descendant and handle retirement,
unmount effects, and the normal structural invalidations. Keep established
peers installed. Do not expose a NodeId to the consumer, repeat retirement,
or catch an invariant panic. This operation creates no authority for a tree
root, a required role, a foreign owner's subtree or a prohibited application
stage. Existing structural and specialized role restrictions remain in
force. A handle or its drop owns neither widgets nor application resources.

Use the operation for the current Composition consumer's Summary and
DocumentEditor component removal and the host's readout removal and existing
post-binding-failure cleanup. Application session retirement, cancellation and
policy for already-retired members remain with the current owners and preserve
their existing behavior. Keep the existing raw WidgetTree compatibility
surface and all mounting and replacement contracts. Qualify wrong phase,
wrong tree, exact retirement despite slot reuse, and intact descendants on
refusal and peers on normal removal, and the actual host's remove and reopen.

## 28. Retained document-strip construction and projection — 2026-12-12

**Status: Binding, additive adoption with HAL-420 sections 1–5.**
The existing sealed Mount vocabulary admits the document_tabs recipe
and its MountedDocumentTabs owned result. The composition installs one
real ScrollArea, its single TabBar content root and explicit ordinary
Close Button chrome children. It keeps required wiring, concrete mount
identity, lawful structural phase, candidate failure cleanup and parent
lifetime ownership under sections 2–5 and 11. It adds no component
runtime, document host or content-switch authority.

HAL-420 defines the checked entry/Close-set projection and public
Close-handle boundary. Unchanged Close mounts survive entry reorder,
metadata and caption changes; only added/removed roles mount/retire.
A private tree-owned complete-child permutation supplies actual
structural order while preserving mounts. Paint-order metadata is not
that operation. No new public raw-node reordering API is admitted.

The new adapter selects its own narrow strip sizing/reveal profile in
the existing ScrollArea owner. It does not change the default
scroll_area adapter in sections 19/23 or impersonate the Toolbar
profile. New Close action enrollment uses existing App APIs within the
same owner update before publication. Structural success does not
promise rollback of separate action-binding failures or external
effects. Application records, views, drafts and replacement selection
remain application-owned. No source conformance is asserted here.

## 29. Toolbar recipes and admitted scoped child owners — 2026-12-12

**Status: Binding, additive to sections 11, 12 and 24.** HAL-419 section 7
specifies the sealed toolbar and toolbar_group recipes and opt-in capture
wrappers. Their outer roots use the existing installer, including reserved
root slots. Complete ordinary Toolbar infrastructure and child output are
ready before success. Existing candidate-only cleanup and checked whole
replacement remain the sole structural owners.

For exactly these recipes, section 12's containing-Flex wording additionally
admits the actual private ToolbarStrip and the actual ToolbarGroup as the
supplied MountScope's direct parent. Tuple/build output, synchronous single
consumption, construction borrow, order and returned-error propagation are
unchanged. No synthetic Flex wrapper, public tree/parent capability, generic
arbitrary-container installer, stored App capability or second runtime is
introduced. Legacy direct construction and all existing recipes remain valid.

## 30. Editing ordinary Flex children — 2026-12-29

**Adopted, additive.** A form builder can insert a row before another row,
move a filled editor between sections and retire the original section.
Append alone cannot place the row. Removing and mounting the editor would
end its editing session. Section 24 replaces content deliberately. Here a
move keeps the same installation, including the private mounts inside a
component. Existing construction, typed updates and replacement retain
their contracts.

### 30.1 Public use

In `halcyon::core::composition`, the following operations take a tree
followed by the arguments listed. The parent arguments are borrowed
`WidgetHandle<Flex>` values. A child argument borrows a
`WidgetHandle<W>` for `W: Widget + ?Sized`, including an erased handle.
Reads borrow the tree immutably. Edits take its exclusive borrow.

| Operation | Success |
| --- | --- |
| `child_handles(tree, parent)` | An ordered `Vec<WidgetHandle<dyn Widget>>` of direct mounts at this instant. |
| `insert_child(tree, parent, index, recipe)` | A pair containing the erased root handle and the normal owned output of the consumed `R: Mount` recipe. |
| `move_child(tree, source, child, destination, index)` | `true` for a changed position or parent. |
| `set_child_flex(tree, parent, child, params)` | `true` for a change to the complete `FlexParams` value. |
| `remove_child(tree, parent, child)` | Unit once this child and its subtree retire. |
| `clear_children(tree, parent)` | The number of direct children retired, including zero for an empty list. |

Each returns a `Result` with `ChildEditError`. Implement Debug, PartialEq,
Display and Error, retaining wrapped sources. Use `Access(WidgetAccessError)`
for access failures, `Mount(MountError)` for recipe failure,
`NotAChild` for mismatched membership, `OutOfBounds { index: usize, len: usize }`
for an invalid insertion gap, `Cycle` for a destination at or below the
moving root, `DifferentHost` for distinct host allocations or tree roots,
`ProtectedRole` for a role or separate allocation that cannot participate
and `InvalidFlex` for a nonfinite or negative layout coefficient.

An application captures the section Flex handles at construction. At its
structural boundary it inserts a captured TextField at index zero, keeps
the typed output for checked property updates, and passes the same field
handle and both sections to move_child. The destination index is a
zero-based gap in the resulting destination list **after excluding the
moving child**. The allowed range is zero through that list's length,
inclusive. This also covers insertion and appending. The ordinal is
independent of z order. Setting the current position or parameters returns
false without invalidation. Use existing checked setters or update_widget
for widget properties, with their ordinary invalidation obligations.

### 30.2 Admission and effects

**INV-408-ORDER.** Only the existing application owner of an ordinary dynamic
collection may edit it, at the existing construction or deferred structural
boundary. A handle confers identity alone. The caller must own both
collections, keep the same interaction domain and respect the lifetimes of
action bindings, focus, capture and application resources. Do not edit
in callbacks, routing, traversal, Layout, transition or Paint. Reject edits
in Layout or Paint before lookup with Access(WrongPhase). Resolve exact
live handles in argument order through HAL-407, check direct membership,
protected relationships, cycle, host and bounds before any structural
effect. Never rebind from a saved node number. A collection controlled by
a declared control order or a private structural role cannot be edited
through these operations. The enclosing Flex may itself be the wired
content of a ScrollArea. Only its ordinary children are editable here.
Do not detach a host allocation or transfer a child across one. A component
and its sealed internal relationships may travel as one ordinary child.

A failed admission cannot run installation hooks or affect topology,
invalidation or lifecycle. Consume an inserted recipe through ordinary
installation, qualify the actual candidate, then publish the requested
order and its outputs. Clean up only the candidate on a returned installation
or qualification failure. Existing hook and invariant panic rules apply.
Preflight the whole direct set for clear. Use normal tree retirement once
per removed root and preserve owner cleanup, stale-handle refusal and
unaffected siblings. No implicit application-resource teardown is added.

**INV-408-MOVE.** WidgetTree alone relinks validated lists. Reuse direct
permutation for reordering. For a transfer, validate and prepare both
orders before changing either. Publish parent and sibling links without an
intermediate callback or fallible gap. Preserve concrete identity, tree ID,
descendants, keys, z order, flex parameters, local editing state, existing
registrations and unrelated siblings. No lifecycle hooks or removal records
for moves. Keep router and layout authority intact. Record geometry causes
on both paths, invalidate affected layout, retained paint and hit testing
including the allocated host, and advance structural generation on changed
topology. Derive new geometry through ordinary layout only. Work may visit
the participating sibling lists, ancestor paths and affected subtrees.
No unrelated tree reconstruction or persistent second collection is needed.

### 30.3 Required evidence

Exercise insertion at real gaps with heterogeneous and nested recipes,
forward and backward reorder, transfer of edited content, layout parameter
and property updates, removal and clear through the external API. Observe
the original handle, edited value, actual parent, sibling traversal,
unchanged peers and new layout and input placement. Check no-op effects,
cleanup after failed construction, phase and membership refusal, stale
and foreign handles, an attempted cycle, invalid index, protected order
and allocation boundaries. Verify removal retires exactly the intended
mounts even after slot reuse. Retain the existing document strip and
customized bar guarantees.

## 31. Showcase desktop composition (2026-12-29)

**Status: Adopted / Binding for this bundled consumer.** Apply the stock
HAL-012 desktop structure on the existing Inputs and Controls screen.
This supersedes only the consumer requirements in §§18.3, 19.3 and 21
that fix the old group shells, caption sizes, placements, insets, gaps
and layout. It also supersedes earlier fixture positions that depend on
that presentation. Keep the actual eleven named sections, contents,
single outer vertical scroll owner with its real direct content Flex,
existing controls, mounts, material and input behavior. The construction
APIs and their lifetime and error guarantees remain in force.

**INV-408-SHOWCASE-FORM.** Compose a flat working surface. At available
content widths of at least 640 use two equal adjoining panes with a
single 1-pixel seam. Below that width stack the same two panes. Use
existing stock section bands or labels with trailing rules. Reserve
a single unfilled GroupBox for the closely coupled calibration controls.
Use its direct content recipe and stock legend. Use HAL-012 spacing,
one label column per pane for ordinary rows and the existing explicit
alignment samples where their demonstrated order matters. Keep all
controls reachable without replacing them on a width change. Preserve
distinct hit zones, clip, text entry, real label semantics, traversal,
scrolling, control order and tooltip behavior. Retain the command row's
ordinary three Button recipes with real Label children and callbacks.

**REQ-408-SHOWCASE-FORM.** Verify first layout, stacking and a return
to two columns on the same live form, with preserved state and tested
control interactions. Cover the ordinary launch at 780 by 900, narrow
and wide views, the toolbar and tab contacts, the bounds of real text
and fields, and band and seam geometry. Check native presentation and
the shared browser entry. Retain independent proof for the general
GroupBox and composition contracts.

## 32. Sealed leading field rows (2026-12-31)

**Status.** Binding and additive for HAL-414 §8. In the existing core::composition module admit form_row(caption, body) as a sealed Mount recipe. Its typed output is exactly that body's existing output. Install a passive FormRow root and its one caption and one body through the existing guarded composition mechanism. A reservation, root placement and optional flex placement apply only to the actual row root. Retain the usual construction checks, exact typed client handles, error propagation, candidate-only cleanup, ordering and publication rules. A checked failure cannot leak a partial caption, child or row. Explicitly marking a direct row as a control-alignment member during installation is permitted. With a containing RetainedSlot the caller marks the slot as the group's direct member. No arbitrary new MountScope parent capability, persistent borrow, raw handle API, second installer or lifecycle. Existing form_field and other constructors retain their shape and behavior.

## 33. Ordinary underlays and inline frames (2026-12-31)

**Status.** Binding additive scope. Use the existing sealed Mount vocabulary, construction guard and checked control-subtree order. No new public implementation trait, surface, overlay, input domain or focus owner.

**INV-408-UNDERLAY.** Provide underlay(background, content) for two separately authored Mount recipes. The private root is one passive layout participant with exactly these two real children. Return the ordered pair of their exact outputs. Support ordinary root Flex placement. Lay out the content with the real incoming constraints. The resolved content size determines the root extent. Give the background that same tight extent and origin. Both receive the same finite final rectangle, with ordinary inherited clipping to it. Do not copy background size, baseline, overflow, alignment or scrolling into the content result. Never invent a finite replacement for a child's unbounded measurement input. Preserve ordinary child viewport requirements. Do not install a scrim, shadow, padding, extra action, navigation scope or backdrop policy. The background may be any ordinary part. A front control wins an overlapping hit. An empty front area grants only the ordinary hit policy of those widgets. No special event forwarding or click-through policy.

At completed construction use HAL-359 §2.5 with both immediate child roots, background then content, in one complete Main 16 group. The root has no paint of its own. Preserve nested member prefixes, ordinary local order and popup ownership. No manual intersection, dynamic masks, layer reassignment or per-frame redeclaration. The closed pair remains present for its lifetime. Use ordinary retained visibility inside a child to hide content. Do not expose a handle that permits replacing a private root's direct member.

**INV-408-INLINE-FRAME.** Provide inline_frame(title, body) as a distinct sealed construction mode of the ordinary private frame in §14, using the stock shared heading and material under HAL-137 §M.10. Support an optional registered leading icon, an optional real trailing Button supplied by the caller at construction, and ordinary root Flex placement. Accept the Button itself. No implied close callback or automatic navigation. Return the body's exact output. The frame directly hosts the required body and only the optional real action. Admit this complete group at Main 16 at construction, in body then action order. Ordinary presentation-only use owns no special hit, focus, Capture, input interception, keyboard navigation or lifetime policy. Inline content remains ordinary working UI. Preserve §14's existing separate modal recipe including its single child, output, visual treatment, viewport policy and consumers.

**INV-408-INSTALL.** For both additions keep the §11–14 phase, live-parent, reserved root and failure contract. Placement and any reservation apply to the real outer root only. On any installation or wiring failure retire only this candidate and every installed descendant exactly once, return the original failure, and preserve the host and existing siblings. Expose no raw private root. No guessed child identity, post-mount scan or task-specific mounting runtime. Dropping successful outputs never unmounts content.

**REQ-408-INLINE.** Verify ordinary and reserved installation and removal, opaque outputs, error cleanup, finite, tight, unbounded and zero sizes, clipping and measurement, real overlapping controls, nested order, sibling preservation, actual activation and retained identity after hiding and restoring foreground content. Prove with actual pixels that later opaque content covers earlier text and glyphs and that exposed text returns with unchanged identities. Exercise both palettes and a second independent consumer unrelated to any showcase.

## 34. Minimum content extent in a viewport (2026-12-31)

**Status.** Binding additive construction. A resizable view may need a finite working area larger than its current viewport. A conventional example is a horizontal arrangement of editing panes. Use an ordinary ScrollArea and a sealed viewport_content(minimum, body) recipe, with minimum expressed as a logical Size and body as one independently authored Mount. The solution changes no existing constructor, ScrollArea behavior, Flex option, overflow policy, mount error or Widget implementation contract.

**INV-408-VIEWPORT-MOUNT.** Reject a negative or nonfinite minimum component with a typed construction error before any tree effect. Support ordinary and reserved-root installation with the same guarded single-child installation and typed output rules as §14. Move the body once, return its exact output and apply any root Flex parameters only to the passive outer root. Failure must retire the installed candidate and its descendants and leave siblings and prior outputs intact. No public raw identity or administrative access to the private root. Preserve the supported checked composition paths and checks of §§11–14.

**INV-408-VIEWPORT-LAYOUT.** Declare the existing viewport constraint requirement. In Layout take the offered finite maximum on each bounded axis and the finite nonnegative incoming minimum on an unbounded axis, or zero when neither is finite. Return that assigned size. For an allocation positive on both axes, use the componentwise maximum of the assigned size and the declared minimum as the body's tight allocation. Give the real body this extent at local origin. Report that extent and any larger actual child content as content_size under PM-005. For a child scrollport identified by LayoutResult::scroll, count only the real allocated viewport as specified in HAL-088. A zero axis, including a provisional measure with no viewport, never starts realization at a synthetic minimum. Offer a tight zero on that axis, with no minimum expansion on the other axis. Preserve finite actual geometry and ordinary final allocation. Use LayoutContext descent and current geometry. No inferred descendant minimum, second measurement algorithm, guessed design size, sticky maximum or dependency on previous scrollbar visibility.

**INV-408-VIEWPORT-AUTHORITY.** The root is a transparent layout participant. It introduces no paint, focus, hit target, scroll state, clip, text, event policy, command, projection, transform, overlay or sizing authority for other descendants. Its child may extend outside the assigned root. The enclosing ScrollArea alone clips, scrolls and maps input. The passive root must not create another scrollport. In a normal viewport a minimum smaller than the assignment fills the available extent. A larger minimum produces real reachable scroll range. A later larger assignment removes that overflow without remounting. No implicit application role or density.

**REQ-408-VIEWPORT.** Cover rejected, finite, fractional, equal, narrow, zero-axis and unbounded offers. Exercise opaque outputs, ordinary and reserved mounting, removal and candidate failure, inner scrolling, a distant focusable child and routed hits before/after scrolling, and resize across a minimum in both directions. The original ScrollArea must finalize its range under the actual tight offer. Child identity and edits survive. Prove with independently authored content and both stock palettes.

## Explicit chrome choices in retained recipes (2026-12-31)

**Binding addition.** `ButtonMountRecipe::with_focus_cue_modality(FocusCueModality)` forwards the existing per-Button choice to its prospective Button under §21 and HAL-328 §12.4. `PanelRecipe::with_radius(f32)` and `PanelRecipe::with_drop_shadow(bool)` forward the corresponding authored Panel choices. All three are consuming builders returning Self. Each last setting wins independently. Omission preserves existing construction, appearance and output. No host substitution, capture, input, identity or layout change.
