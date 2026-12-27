---
doc-id: halcyon-guide-application-structure
class: first-class
authority: explanatory-non-binding
halcyon-revision: 85202ba1d138eca028c3ecdb363799c27cdceaeb
verified-at: 2026-11-29
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-018
  - SPEC-HAL-154
  - SPEC-HAL-260A
  - SPEC-HAL-267
  - SPEC-HAL-309
  - SPEC-HAL-353
  - SPEC-HAL-354
  - SPEC-HAL-406
  - SPEC-HAL-407
  - SPEC-HAL-408
  - SPEC-HAL-409
  - SPEC-HAL-410
  - SPEC-HAL-414
  - SPEC-HAL-425F
  - SPEC-HAL-427
---

# Application structure

For a first application, [build a three-step review](#keep-one-screen-while-the-user-moves-through-steps)
in one file. For a larger example, start with the
[resizable workspace](#build-a-resizable-workspace) or [follow an edit
across a document switch](document-workspace.md).

TODO is the canonical single-screen reference application in
[`examples/todo/`](../../examples/todo/README.md). It combines a project tree,
a provider-sorted task list, contextual task drafts, command menus and ordinary
App modals. Native `todo` and browser `web_todo` compile the same application
source. Use [Getting started](getting-started.md) for the minimal independent
crates.io application.

Starter Kits and application templates remain planned development directions;
they are not part of the current distribution.
The registry revision in this guide's metadata belongs to the historical
qualification sections below. The canonical TODO example uses the current
framework checkout, including its cell, menu, readout and popup implementation;
those additions are not attributed to the immutable 0.272.0-beta registry archive.

## Keep one screen while the user moves through steps

You are building a shipment review. The title and two buttons stay in
place. The center shows the requested quantity, the available stock or
the decision. What changes when the user presses Next?

Only the current step. This is enough information to derive the next
caption. A single `Screen` can host the whole review. Later you can
replace one part with a form or open a second window without changing
the rule that calculates the shortage.

Use the [separate Cargo project](getting-started.md#create-a-separate-cargo-application)
from Getting started with the same [native checkout](index.md#learn-by-building).
In `halcyon-counter`, create `src/bin` if needed and save the next three
Rust blocks in order as `src/bin/review.rs`, with one blank line between
blocks. Keep the counter in `src/main.rs`.

### Decide what the page should say

Start with two questions. How many units are missing? Which fact does the
user want to see right now? A command-line client can use the first
answer without knowing a review window exists.

~~~rust
use halcyon::{
    core::composition::{build, flex, widget},
    prelude::*,
};

struct Stock {
    requested: u32,
    available: u32,
}

impl Stock {
    fn shortfall(&self) -> u32 {
        self.requested.saturating_sub(self.available)
    }
}

#[derive(Clone, Copy)]
enum Move {
    Back,
    Next,
}

#[derive(Clone, Copy, Default)]
enum Step {
    #[default]
    Request,
    Stock,
    Decision,
}

impl Step {
    fn navigate(&mut self, command: Move) {
        *self = match (*self, command) {
            (Self::Request, Move::Next) | (Self::Decision, Move::Back) => Self::Stock,
            (Self::Stock, Move::Next) => Self::Decision,
            (Self::Stock, Move::Back) => Self::Request,
            (step, _) => step,
        };
    }

    fn caption(self, stock: &Stock) -> String {
        match self {
            Self::Request => format!("1 of 3 - Requested: {}", stock.requested),
            Self::Stock => format!("2 of 3 - Available: {}", stock.available),
            Self::Decision if stock.shortfall() == 0 => "3 of 3 - Ready to ship".into(),
            Self::Decision => format!("3 of 3 - Missing: {}", stock.shortfall()),
        }
    }
}
~~~

`Stock` is the application data this particular task needs. In a larger
client it could be a snapshot provided by an application that talks to
a warehouse system. The application would still own checking availability
and reserving inventory. This review only reads a snapshot.

`Step` and `caption` play the role of a small presentation model, often
called a ViewModel. Back at the first step and Next at
the last step deliberately leave the page unchanged. The test below checks that policy.
Neither type uses a widget or an event context.

### Connect the buttons and the page

Append the second block. `ReviewScreen` owns the snapshot, the current step and
the receiver for this instance. The widget tree owns all four controls.
`page` holds the identity of the installed label. The title and buttons
never need to be looked up again, so their handles are unnecessary.

~~~rust
struct ReviewScreen {
    stock:    Stock,
    step:     Step,
    commands: LocalCommands<Move>,
    page:     Option<WidgetHandle<Label>>,
}

impl Screen for ReviewScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let moves = cx.bind_local_commands(&mut self.commands).expect("review owner");
        let page = Label::new(self.step.caption(&self.stock));

        self.page = Some(
            cx.mount(flex(
                Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(12.0),
                build(|scope| {
                    scope.mount(widget(Label::new("Shipment review")))?;
                    let handle = scope.mount(widget(page).capture())?;
                    scope.mount(widget(Button::with_text("Back").on_click(moves.callback(Move::Back))))?;
                    scope.mount(widget(Button::with_text("Next").on_click(moves.callback(Move::Next))))?;

                    Ok(handle)
                }),
            ))
            .expect("review controls"),
        );
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(page) = &self.page else { return };
        let stock = &self.stock;

        let result = self.commands.settle_with(cx, &mut self.step, Step::navigate, |step, cx| {
            LocalCommandProjection::checked(
                cx,
                |tree| tree.set_label_text(page, step.caption(stock)),
                |error| eprintln!("Cannot update the review: {error}"),
            )
        });

        match result {
            Ok(done) => {
                if done.report.has_failures() {
                    eprintln!("Review input failed: {:?}", done.report);
                }
                if done.state == LocalCommandSettlementState::Retired {
                    self.page = None;
                }
            }
            Err(LocalCommandSettleError::Suspended) => {}
            Err(error) => eprintln!("Cannot process review input: {error}"),
        }
    }
}
~~~

Read the two callbacks in the order you encounter them at runtime.

- **`mount`** installs one column. The inner builder returns the captured
  handle after adding the buttons. Each button's weak emitter submits
  a different `Move` to the same receiver. If fixed construction fails,
  this small program stops at the corresponding `expect`.
- **`flush_pending_actions`** runs after input routing. `Step::navigate`
  changes only the step. The checked write uses the current step and stock
  to update the same label. If the write is refused, the new step is already
  chosen. A later projection retry can show that page without another Next.

This fixed, read-only review logs integration errors to the terminal.
A suspended receiver waits. A retired receiver drops its page identity.
Pending work and a refused projection stay with the receiver for the
next eligible opportunity. See [what each outcome means](local-commands.md#read-the-result-at-three-levels).
The first traversal mounts the review. The default retains those controls
on later traversals, so changing a step updates the same page Label.

### Run the review

Append the third block to `src/bin/review.rs`.

~~~rust
fn main() {
    let review = ReviewScreen {
        stock:    Stock { requested: 12, available: 9 },
        step:     Step::default(),
        commands: LocalCommands::default(),
        page:     None,
    };
    App::new(AppConfig::new("Shipping").with_size(440.0, 320.0)).run(review);
}

#[test]
fn the_decision_uses_the_supplied_stock() {
    let mut step = Step::default();
    step.navigate(Move::Next);
    step.navigate(Move::Next);
    step.navigate(Move::Next);

    let mut stock = Stock { requested: 12, available: 9 };
    assert_eq!(step.caption(&stock), "3 of 3 - Missing: 3");
    stock.available = 14;
    assert_eq!(step.caption(&stock), "3 of 3 - Ready to ship");

    step.navigate(Move::Back);
    assert_eq!(step.caption(&stock), "2 of 3 - Available: 14");
}
~~~

From the `halcyon-counter` directory run these commands.

~~~sh
cargo test --locked --bin review
cargo run --locked --bin review
~~~

Press Next twice. The requested 12 and available 9 lead to **Missing: 3**.
Press Next again, then Back. You should be on the stock page. Change
`available: 9` in `main` to `available: 14` and restart. The last page now
reads **Ready to ship**. The test covers both cases without creating a
window. It supplies the new stock explicitly. A live subscription would
need its own path for receiving data and updating the current page.

### Choose the smallest change that fits

| What the user does | What needs to change | Example to follow |
| --- | --- | --- |
| Moves to the next fact | A property on the same label | `ReviewScreen` above |
| Resizes the list beside an inspector | Layout of the two installed panes | [Split panes](#build-a-resizable-workspace) |
| Changes from a text editor to a different form | One child of a stable container, after draining the old form | [Document workspace](document-workspace.md#process-the-old-editor-before-switching) |
| Leaves the whole task and can navigate back | The active screen entry with its enter and leave callbacks | [`AppRoot::push_screen` and `pop_screen`](../../src/core/app/app_root.rs#L110-L196) |
| Keeps a second view open beside the first | A separate native window with its own screen and lifetime | [Analysis views](background-jobs.md#observe-two-kinds-of-result) |

A view can be as small as the composition and label write in this example.
Extract a function when a group of controls has a useful name. Give it a
struct when you need to keep its handles together. Give it a separate
screen entry when it needs that lifecycle. None of these decisions
requires a particular directory structure.

### Scope of the review example

The three blocks above built and the state test passed in a separate native
project using the `0.296.0-beta` source checkout with default features.
The earlier `0.294.0-beta` consumer passed the state test and the optional
two-page test on macOS arm64.

On 2026-12-26 the earlier `0.292.0-beta` program at
`29388647dd6dc9e5bbea177c94b09425194b16c4` built as a separate native
binary and its state test passed. At that revision a temporary copy used
the [application input fixture](../../src/tests/app/local_commands_tests.rs)
to route Back and Next for both quantities. It checked the captions and
label identity at both ends of the sequence. See `Fixture::drain_input` for
the maintained input route. The desktop walkthrough is manual.

The shipment rule and presentation model are example policy
(authority **none**, implementation **implemented**). These framework
contracts are **binding** and **implemented** in the cited scope.

| Operation | Contract | Source |
| --- | --- | --- |
| Mount, settle and retain controls | [HAL-410 sections 2–4](../specs/SPEC-HAL-410-Application-Screen-and-Window-Integration.md), [HAL-408](../specs/SPEC-HAL-408-Component-Composition-and-Lifecycle.md) | [`Screen`](../../src/core/app/screen.rs#L26) |
| Bind and process commands | [HAL-425F section 9](../specs/SPEC-HAL-425F-Ordinary-Application-Local-Command-Intake.md) | [`bind_local_commands`](../../src/core/app/local_commands.rs#L758), [`settle_with`](../../src/model/local_commands.rs#L922) |
| Update an installed label | [HAL-407](../specs/SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md) | [Checked label write](data-and-update-patterns.md#follow-one-write) |

## Review and reserve a shipment

Run [`shipment_review`](../../examples/shipment_review.rs) from the
[shared checkout](index.md#learn-by-building) root.

~~~sh
cargo run --locked --example shipment_review
~~~

The **Available** readout starts at **8**. Type **12**, choose **Review**,
then **Reserve**. The status says **Only 8 available. Edit the quantity and
review again.** The field still contains **12**, and availability is **8**.

Change the field to **3**, then choose **Review** and **Reserve**. The readout
shows **5**, and the status says **Reserved 3. 5 left. Back starts a new
request.** A second **Reserve** keeps that receipt and **5**. **Back** returns
to quantity entry with **3** in the field and **5** available.

Start again with **8**. Enter **2**, choose **Review**, then change it to
**3** and choose **Reserve**. The status asks you to review the current
quantity and availability stays **8**. Review the new amount and reserve
it to get **5**.

`Inventory::reserve` owns the stock rule. It takes a `NonZeroU32` and uses
checked subtraction to return a `Receipt` or `Shortage`. `Review` owns
the draft, the confirmed quantity and the status caption. An edit changes
the step back to quantity entry. `Form` owns the value slot and the handles
for the stock readout and status. `ShipmentScreen` stores these values so
it can mount the form, take an edit before a command and settle the receiver.
It delegates the stock decision to the plain Rust application code.

~~~rust
let result = self.commands.settle(cx, |work, cx| {
    if let LocalCommandWork::Command(command) = work {
        self.review.apply(command, &mut self.stock);
    }

    // Recovery starts here. Neither write can reserve stock.
    show_edit = false;
    form.project(&self.review, &self.stock, cx)
});
~~~

A shortage is a business refusal. The view can complete its projection by
showing the shortage. The two checked writes run in order, and a refusal of
the second leaves any completed first write in place. A later `ProjectOnly`
opportunity writes the current step and stock. An equal readout counts as
complete, and `Inventory::reserve` runs only on a delivered, confirmed
command. [Local commands](local-commands.md#what-if-the-reducer-cannot-finish)
explains the difference between the decision, projection and settlement.

To reserve a different quantity, edit it and choose **Review** before
choosing **Reserve**. That is a new application operation. A retry of
the status write only shows the receipt for the earlier operation.

Run the business and step tests without opening a window.

~~~sh
cargo test --locked --example shipment_review
~~~

The earlier editable example was qualified at the `0.293.0-beta` source
`e8628c41e27af72b94fb3bf746615ff47d9b3994`.

## Where does the application live?

Imagine running two copies of the shipping review against the same
warehouse. One operator is checking stock. Another is reading the
decision. The stock figure can be shared. Each review keeps its own current page. One of them closes the window. Which
objects should disappear?

The answer determines where to keep each fact. For this exercise, use
the [review above](#keep-one-screen-while-the-user-moves-through-steps)
as written. The connected client below is a design exercise. The review
itself has no transport or reservation command.

| Role | In the review | With a long-running warehouse process |
| --- | --- | --- |
| Application and model | `Stock` and the shortage calculation | A client session can expose the latest accepted snapshot, validate a request, submit it and track its outcome. The warehouse owns the authoritative reservation. |
| ViewModel or presentation model | `Step`, `navigate` and `caption` | Each review chooses a page and derives the text, pending indicator and available actions for that page. |
| View | The title, controls, label handle and label write | One part could show a stock list and another a summary. Each knows its own widgets. |
| Screen | `ReviewScreen` connects commands and mounting | It coordinates those parts with the current screen entry and hands accepted data to the right review. |

The word *model* in MVVM can cover a whole application API. A row is
just one thing that API can return. The client application can continue
to exist while a particular screen is gone. A remote engine can also
outlive the client. A local application can put the same operations
behind ordinary Rust methods. The Halcyon `App` that starts the UI
does not decide where either application keeps its business rules.

### Follow a reservation through a connected client

In this design, a second screen can also show the accepted stock.
A CLI could invoke the same client operation. Replacing the transport
with a local call would leave the presentation code intact.

~~~mermaid
flowchart TD
    A["Reserve button"] --> B["Screen"]
    B -->|"Reserve 12"| C["Client application"]
    C -->|"Request"| D["Warehouse"]
    D -->|"Result"| C
    C -->|"Accepted state"| E["Review ViewModel"]
    C -->|"Accepted stock"| F["Stock list ViewModel"]
    E --> G["Review view"]
    F --> H["Stock list view"]
~~~

The arrows describe information flow. The screen can pull these
values at its normal update point. The client needs no reference to
a widget or a presentation model.

### Move one responsibility at a time

Trace **Next** and **Reserve** separately. Next changes a page. It can
run offline, repeatedly, without changing inventory. Reserve asks the
application for an operation with an outcome that may arrive later.
Going back one page cannot undo it. In particular, do not put that
request in a caption builder or a projection that can run again.

1. Keep the existing `Step` test. Changing the stock from 9 to 14
   while on the decision page changes the caption without another Next.
2. Consider a second `Step` still at Request. Passing it the same
   stock leaves its requested quantity at 12. This is a useful first
   test for accidentally shared presentation state.
3. Close the first review before a reply arrives. The client may still
   need to record the operation's outcome. A new review of the same
   item gets a fresh mount and reads the accepted state. Never write
   the reply through a handle captured by the closed review.

### Test two page choices against one snapshot

Append this optional fourth block to `src/bin/review.rs` after one blank
line. Run `cargo test --locked --bin review` in `halcyon-counter`.

~~~rust
#[test]
fn two_reviews_keep_their_own_page() {
    let mut stock = Stock { requested: 12, available: 9 };
    let mut picking = Step::default();
    let dispatch = Step::default();

    picking.navigate(Move::Next);
    picking.navigate(Move::Next);
    assert_eq!(picking.caption(&stock), "3 of 3 - Missing: 3");
    assert_eq!(dispatch.caption(&stock), "1 of 3 - Requested: 12");

    stock.available = 14;
    assert_eq!(picking.caption(&stock), "3 of 3 - Ready to ship");
    assert_eq!(dispatch.caption(&stock), "1 of 3 - Requested: 12");
}
~~~

The two `Step` values stand in for two independent presentation
models. The same stock change affects only the caption that depends
on availability. The test asks each model for a caption explicitly.
It establishes no automatic subscription or network delivery.

For a reply that outlives a view, follow the
[separate lifetimes in the analysis example](background-jobs.md)
and [the two-window editor](multi-window-editors.md). For the
difference between presentation failure and a rejected operation,
see [what the reducer can report](local-commands.md#what-if-the-reducer-cannot-finish).

### How much separation earns its keep?

In [Hello World](../../examples/hello_world.rs), `Counter::increment` and
`Counter::text` need only application state. Its View keeps the mounted
label's identity and uses independent readout settlement. The earlier
explicit counter was checked with `0.295.0-beta` at
`b89282527d6e1fb2b08db102faef20e94c794725`. In the review above,
`Step::caption` likewise derives text from application values. The review
uses `settle_with` because its page must be current before later navigation
input proceeds. Recovery projects the chosen page without another Next.

Extract a view when the same controls appear twice or a group of
handles must be replaced together. Separate an application operation
when it should work with the window closed. Give a step its own screen
when it actually needs independent navigation and lifetime. These
are decisions you can make independently, without a new trait or a
directory for each role.

The earlier versions of both state tests passed in a separate native consumer with
`0.292.0-beta` at `b6945ecbf40837cd08723d8a7588f087657851c2`
and default features.
The connected client is an example of application policy.

## Build a resizable workspace

A counter fits in one view. A workspace usually has parts that should be
designed separately, such as a browser on the left and an inspector on the
right. Put each part in its own Rust function, then let `SplitPane` allocate
space for the two parts and handle the divider.

### Run the complete application

This native walkthrough was verified against Halcyon source revision
`370be7a969f43e377a82290928e7fe1bfa9f6957`.
Run it from the checkout root. The published `halcyon-rs` `0.274.0-beta`
archive does not contain the composition APIs used here.

```sh
cargo run --locked -p halcyon-rs --example split_pane
```

The [complete SplitPane application](../../examples/split_pane.rs) opens a
window with two lists and an Inspector. Drag the divider between the lists,
then drag the divider next to the Inspector. The bottom list has deliberately
wide labels. Scroll it horizontally to read the rest of a line.

Replace **Retained note** in the Inspector with a note of your own. Choose
**Left**, **Bottom**, and **Right**, then **Collapse** and **Expand**. The note
comes back in the same editor. This is a placement change within the running
window, not persistence across application restarts.

### Put the structure in `mount`

A recipe is a Rust value that describes one installation. Creating it does
not mount a widget. The demo builds its pane recipes in ordinary functions,
then mounts the nested result in `Screen::mount`. It does not construct an
empty split, look up its children or replace a widget after the children
appear.

This is the actual top-list function from the complete application. `flex`
arranges its labels and `scroll_area` binds the resulting column as its only
content root. The function can be used without knowing which split or Screen
will host it.

```rust
fn top_left_pane() -> impl Mount<Output = ()> {
    scroll_area(flex(
        Flex::column().with_spacing(8.0).with_padding(EdgeInsets::all(16.0)),
        build(|scope| {
            for i in 0..30 {
                scope.mount(widget(Label::new(&format!("Top-Left Item {}", i + 1))).with_z_order(i))?;
            }
            Ok(())
        }),
    ))
}
```

In the same application's `Screen::mount`, `body` is the installed outer
column and `tree` is the Screen's widget tree. After the toolbar is in place,
one mount connects the three pane functions:

```rust
let (split, _) = mount(
    tree,
    body,
    split_pane(
        Axis::Horizontal,
        split_pane(Axis::Vertical, top_left_pane(), bottom_left_pane())
            .initial_ratio(0.5)
            .leading_min(80.0)
            .trailing_min(80.0)
            .on_ratio_changed(|r| println!("[SPLIT] Vertical ratio: {:.2}", r)),
        inspector_pane(),
    )
    .initial_ratio(0.4)
    .leading_min(150.0)
    .trailing_min(200.0)
    .on_ratio_changed(|r| println!("[SPLIT] Primary ratio: {:.2}", r))
    .with_flex(FlexParams::flexible(1.0))
    .capture(),
)
.expect("SplitPane composition");
self.split = Some(split);
```

The outer split is horizontal. Its first child is a vertical split containing
the two lists. Its second child is the Inspector. As a flexible child below
the toolbar, the outer split receives the rest of the Screen's height.
`Axis::Horizontal` initially puts the second child on the right, and
`Axis::Vertical` initially puts it below the first. The pane arguments name
the original child roles. Moving the Inspector to the left changes where the
second child appears, not its role or tree identity.

Put things the pane needs, such as captions, controls and scrolling, in the
pane recipe. Set the pane sizes and ratio on the parent split. Axis selection
and scroll direction are independent. The wide list explicitly calls
`with_horizontal_scrollbar(true)` on its `scroll_area` recipe. The other
areas stay vertical-only. The option enables horizontal overflow handling
when needed and leaves vertical scrolling enabled.

### Capture only what the Screen uses later

The outer split is captured because the toolbar changes its placement after
mounting. A `WidgetHandle<SplitPane>` identifies that one mounted split. It is
not a reference to the widget and does not keep it alive. The tree owns the
split and its two real children. The lists and Inspector do not need to expose
their widget IDs to the toolbar.

The placement buttons send commands to the Screen. The Screen reads the
current placement and calls `request_split_pane_placement` in
`flush_pending_actions`, not inside a button callback or `update`. The
placement owner settles the request without remounting either panel.
Collapse excludes the Inspector from layout, painting and input while
leaving its widgets mounted. Expand admits those widgets again.

`mount` returns the outputs of the two pane recipes in their argument order.
Capturing the split adds its handle alongside those outputs. A returned
installation error removes the failed candidate subtree and keeps previously
mounted siblings. The demo's `expect` checks a fixed construction invariant.
It is not the error policy for an editor that may retire or be reopened.

### Make one change

In `examples/split_pane.rs`, change the initial ratio of the **outer** split
from `0.4` to `0.5`. Leave the inner split and the panel minimums alone. Close
the previous window and run the same command. More of the initial width now
goes to the left workspace. The ratio expresses the first child's intended
share, subject to the actual allocation and minimum sizes. A different ratio
does not require changing either pane builder.

The [Workbench](../../examples/showcase/tab_workbench.rs) uses this same
construction for a TreeView, a ListView, a scrolling controls wall and an
Inspector. To go beyond fixed pane roles and mount multiple independent
copies of an application component, continue to
[Independent components and a native consumer](#independent-components-and-a-native-consumer-current-source).

### Source and evidence

The construction and placement contracts are binding and implemented for
this source path. See [HAL-408, two-pane construction](../specs/SPEC-HAL-408-Component-Composition-and-Lifecycle.md#22-closed-two-pane-splitpane-construction),
[HAL-408, horizontal scrolling](../specs/SPEC-HAL-408-Component-Composition-and-Lifecycle.md#23-opt-in-horizontal-scrolling-for-closed-scrollarea-construction),
and [HAL-267, retained placement](../specs/SPEC-HAL-267-SplitPane-Container-and-Resize-Invariants.md#18-retained-auxiliary-pane-placement-and-collapse).
Use the [composition API](../../src/core/composition.rs) for signatures and
the existing [typed widget access guide](data-and-update-patterns.md#current-source-update-a-mounted-widget)
for what to do when a mount has retired.

On 2026-12-07, an ordinary Cargo run on macOS 27.2 opened the demo and closed
normally. A separate controlled native Rust test of the same Screen routed
the divider drags, both scroll axes, the note edit and the five toolbar
commands through the normal engine. It verified that the note and its
original editor survived the placement changes and collapse/reopen. The
interaction evidence is from the routing test, not desktop input. This
walkthrough does not qualify browser, Windows or Linux runtime.

### Keep proportions when an inspector is recreated

To reopen a removed inspector at the last proportions the user settled, save
the live split's preferences before removing it and seed the new split from
that value. The complete [TODO application](../../examples/todo/README.md)
uses this flow in its [Screen owner](../../examples/todo/screens/home.rs).

**Current-source usage, absent from published `0.274.0-beta`.** This subsection
was verified on 2026-12-10 against source
`4fa7be0b28ab6784e0bbcfe09456e909e7ddbbbd`; the preference API was introduced
in `30e6d3272b83dd2686d5daa51107818d74041cc5`. These pins cover this addition,
separately from the earlier native SplitPane walkthrough and guide metadata.
Run the complete consumer from the checkout root:

```sh
cargo run --locked -p halcyon-rs --example todo
```

Double-click a task's name in the **Task** column, or press Enter on its
focused row, to open the inspector. Drag the divider and release it to settle
a different proportion. With no editor or popup active, click that task name
in **Task**, then press plain row Escape. The name is painted row content;
completion, Priority and Due date have separate control paths. Divider focus
alone does not close the inspector. Double-click that name to reopen: its
draft and the settled proportions return. Double-click the inspector divider
to reset to the authored `0.634` first-pane share, subject to the available
space and panel minima.
These are instructions for expected behavior, not a new desktop-input record.

TODO's `Mounted` bundle is application-owned state containing handles to
tree-owned widgets. It also owns one saved `SplitPaneRatios` value between
inspector attachments. The currently mounted SplitPane owns settled input
choices; the saved value is not a second live ratio owner.

At post-route settlement, `Mounted::project_inspector` resolves the current
task-region handle and reads the settled pair immediately before its existing
replacement/removal. This contiguous excerpt is from that method, with `tree`
supplied by the Screen's ordinary settlement context:

```rust
let region = tree.resolve_widget(&self.task_region).expect("current task region");
let split = tree.widget_handle::<SplitPane>(region).expect("current task/inspector split");
self.task_split_ratios = tree
    .read_widget(&split, SplitPane::preferred_ratios)
    .expect("current task/inspector preferences")
    .expect("valid task/inspector preferences");
let form = tree.resolve_widget(&inspector.root).expect("current inspector root");
tree.replace_widget_only(region, Box::new(Flex::column()));
self.task_region = tree.widget_handle::<Flex>(region).expect("restored task column").erase();
tree.remove_node(form);
```

The erased task-region handle is needed because that concrete widget alternates
between Flex and SplitPane. The checked read uses its current incarnation;
the retired split's handle cannot select the new one. These `expect` calls
assert this example's fixed owner and configured-preference invariants.
Expected dynamic retirement needs its own handling, as explained in
[checked widget access](data-and-update-patterns.md#current-source-update-a-mounted-widget).
An invalid raw preference returning `Ok(None)` is distinct from a
`WidgetAccessError`; neither is silently replaced with a default here.

The same method constructs the new split after mounting the actual form.
`INSPECTOR_INITIAL_RATIO` is the authored `0.634` choice; `task_pane` is the
retained list pane and `form` is the new inspector root:

```rust
let split = SplitPane::horizontal(task_pane, form)
    .with_compact_gutter(true)
    .initial_ratio(INSPECTOR_INITIAL_RATIO)
    .with_preferred_ratios(self.task_split_ratios)
    .leading_min(410.0)
    .trailing_min(300.0)
    .with_interaction_policy(VISIBLE_DIVIDER);
```

These are focused excerpts, not separate programs. The complete Screen supplies
the imports, saved pair, form and list. A raw SplitPane applies `initial_ratio`
before `with_preferred_ratios` to keep reset independent of the saved choice.
The [sealed recipe](../../src/core/composition.rs) applies its retained seed
after the authored ratio regardless of recipe option order.

The [SplitPane API](../../src/widgets/split_pane.rs) exposes
`halcyon::widgets::split_pane::SplitPaneRatios` as an owned Copy pair. Fractions
measure the original first pane; actual widths still obey current minima.
`preferred_ratios` excludes an unfinished drag and any preview discarded by
cancelling an active resize. A smaller layout may constrain the visible
panels without changing the saved preference. The existing diagnostic
`on_ratio_changed` examples above remain useful: that advisory callback may
report previews or constrained cancellation values. It is not a commit
notification or the value to save after every Move. A qualified release
settles without an additional callback.

Closing TODO's inspector retires it; the task ListView and its body remain.
This differs from the earlier demo's retained placement/collapse operation.
Saved proportions last for one `Mounted` bundle. Full Screen reconstruction
starts from the authored defaults. This adds no process storage or session
restoration.

See [HAL-267 section 19](../specs/SPEC-HAL-267-SplitPane-Container-and-Resize-Invariants.md#19-settled-ratio-preferences-and-independent-construction-seed-2026-12-09)
for the adopted preference contract. At the pinned source, the lifecycle test
`inspected_task_drafts_and_command_scopes_survive_focus_and_retirement` in the
Screen owner checks close/reopen, independent reset, cancellation after a real
minimum clamp and unfinished-drag removal through ordinary routing and layout.
TODO's 46 tests, the hosted lifecycle witness and WASM compilation passed.
That qualification added no native window run, physical input, browser runtime,
performance result or process/session-restoration proof.

## Replace an editor without losing the one that is open

Suppose a user is editing document A and chooses to open document B in the
same area of the window. Opening B can fail. The user should still be able to
edit A afterward, without reopening it or recovering the draft. The source
example below shows how to get that behavior while leaving the other open
editors alone.

### Try it with the current source

Run this from the Halcyon checkout. The command uses the example workspace's
lockfile and requires its dependencies in the local Cargo cache.

```sh
cargo run --locked --offline --manifest-path examples/composition/Cargo.toml -p halcyon-composition-host --example window_composition
```

The [native entry](../../examples/composition/host/examples/window_composition.rs)
starts a normal `App::run`. It opens two editors for A and one summary for B.
An editor's draft is the text you typed but have not committed with **Apply**.
Each editor has its own draft even when two editors show the same document.

1. Type a different draft in each A editor without applying either.
2. Click **Retarget** in the first editor. In this example the button switches
   between A and B. The replacement shows B and appears at the end of the
   list. Scroll down if you do not see it. The second A editor stays open
   with the text you typed into it.
3. Click **Retarget** in the B editor. It opens A again and shows the draft
   from step 1. That is a new attachment for the same document, not a reuse
   of its old input field or callbacks.

This is a native example built against the checked-out Halcyon source. It is
not a browser example or a guarantee about the published `0.274.0-beta`.
The [complete example and its commands](../../examples/composition/README.md)
also show how to open a second native window.

### Put the decision in the code that owns the open editors

The [reusable editor](../../examples/composition/components/src/lib.rs) knows
how to build an editor for a supplied document service and how to bind its
own buttons. It does not choose which editor to replace. The
[screen that arranges the editors](../../examples/composition/host/src/lib.rs)
owns the **Retarget** command and makes that choice. The
[document service](../../examples/composition/components/src/documents.rs)
owns saved text, drafts and live editor sessions.

In the screen's existing `flush_pending_actions` pass, settle pending text
against A before opening B. Use `DocumentEditor::mount_under` to build B beneath
the existing content handle, then `bind_actions` to connect its controls.
The screen supplies a `DocumentPort`. On **Add**, it uses the usual document
service. On **Retarget**, it uses a port that prepares B without registering
another live session. Both use the same editor constructor.

The editor uses `halcyon::core::composition::try_mount_flex_under` for
construction. That operation checks the live parent and cleans up its own
subtree on a returned construction error. A later binding failure uses the
candidate's checked removal. Neither step removes A.

Only after B is ready does the screen remove A and publish B. Preparing B
does not consume another place, so the switch can succeed even when all seven
places are in use. A failed open does not retire A's session or publish B.
On success, A's draft stays with A and its old preview cannot target the new
editor. Work owned by the document is separate.

The screen calls the same editor constructor and removal operations it uses
for ordinary **Add** and **Remove**. It does not reach into the editor to
find text fields or rewrite the widget tree. That is what makes this a
reusable part. Halcyon gives the screen a way to build or remove a particular
mounted subtree. The application decides when to replace it and what to do
with its data. A handle identifies the current mount. It does not own it or
remove it when its Rust value is dropped.

### Check the refusal path

Run the focused Host test from the same checkout.

```sh
cargo test --locked --offline --manifest-path examples/composition/Cargo.toml -p halcyon-composition-host retarget_refusal_keeps_the_live_editor
```

The test takes B's target draft location before requesting the switch, so the
real document service refuses to open B. It drives the same **Retarget**
action and checks that A remains usable. The example's separate **Unavailable
service** button demonstrates a failed add, not a failed retarget.

This walkthrough was verified against code revision `978b3d442a5619b5fb3a8e94a6b24878dae70eb8`.
It is a current-source workflow under [HAL-408](../specs/SPEC-HAL-408-Component-Composition-and-Lifecycle.md)
and [HAL-409](../specs/SPEC-HAL-409-Application-State-and-Communication.md).
The native example opened and closed normally. The replacement and refusal
checks use the actual screen's action and settlement in controlled tests.
This does not qualify desktop input, physical HID or browser runtime.

## Canonical application tree

```text
examples/
├── todo/
│   ├── main.rs
│   ├── app.rs
│   ├── model/
│   │   ├── mod.rs
│   │   └── fixtures.rs
│   ├── screens/
│   │   ├── mod.rs
│   │   ├── home.rs
│   │   └── overlays.rs
│   └── views/
│       ├── mod.rs
│       ├── toolbar.rs
│       ├── footer.rs
│       ├── projects.rs
│       ├── tasks.rs
│       └── inspector.rs
├── web_todo.rs
└── web_todo/
    └── index.html
```

The [native README](../../examples/todo/README.md) owns native run/test commands.
The [Web README](../../examples/web_todo/README.md) owns target installation,
matching export tools and loopback serving commands. Native-only development
does not need browser tools. There is one application implementation and one
App/WidgetTree in either standalone entry.

## Entry points and module ownership

| File or module | Responsibility |
| --- | --- |
| `todo/main.rs` | Native entry and public `TodoScreen`, `run` and `todo_theme` exports for source sharing. Importing the module does not start an App. |
| `todo/app.rs` | Standalone App and Light-default Regular-density theme, initially 1080 × 660 logical pixels. |
| `web_todo.rs` and `web_todo/index.html` | WebGPU startup, export loading and startup-error reporting for the same application. |
| `todo/model/` | Pure tasks, stable identities, civil dates, project membership, filters, drafts and task commands. |
| `todo/views/` | Toolbar/Search, footer projection, TreeView/ListView adapters and typed task-form composition. |
| `todo/screens/` | Mount-only Screen lifecycle and lawful settlement of values, routed intents, menus and modals. |

These are recommended module boundaries with authority `none`, not a required
consumer architecture. Ordinary Rust modules suffice for this application.
Introduce a separate crate only when a real independent dependency, testing or
reuse boundary warrants it. Applications need not reproduce framework internals.

## Parent mounting

The runnable [Hosted TODO](../../examples/hosted_todo/README.md) supplies the
complete native/Web recipe. Its [parent Screen](../../examples/hosted_todo.rs)
owns a Workspace header and flexible content frame, then mounts the canonical
`todo::TodoScreen` with a reborrow of the same App/tree and that explicit parent.
Importing either module has no startup side effect. Only the parent is registered.
Both parent and child implement `Screen::mount` directly. The parent constructs
its header/frame with recipes and resolves the captured frame only for the
immediate child mount; no dummy Widget or private child-topology access is needed.

The parent forwards `on_enter`, `on_leave`, `handle_input` (including its actual
consuming result), `flush_pending_actions`, `update`, `mark_rebuild` and
`take_rebuild_flag` once. It also forwards `action_definitions`,
`default_action_request`, `evaluate_action`, `execute_action`,
`evaluate_action_confirmation` and `complete_action` with unchanged arguments.
AppRoot indexes the registered parent's definitions; merely mounting widgets
does not enroll child actions. These delegates preserve the actual TODO owner,
including Apply/Cancel and Delete's qualified confirmation continuation.

The same App owns input, rendering and New task/Delete modals. Ordinary edits
retain both roots. A child rebuild request replaces the enclosing Screen and
its header too; leaving and returning creates fresh concrete mounts. This host
documents only its concrete child's required hooks: it does not establish
arbitrary Screen embedding, multiple child action namespaces, independent nested
navigation, app events/signals, modal-as-child behavior or retained multi-window
attachment. Plain composition remains appropriate for subviews without their
own Screen lifecycle. These are current-source APIs, not published `0.274.0-beta`.

## Retained native windows in current source

The complete [Experiment Editors guide](multi-window-editors.md) and
[runnable example](../../examples/window_editors/README.md) demonstrate two
instances of one Screen in separate native windows. Each owns its retained
controls, draft, FormBinder, actions and local modals. Only committed experiment
values are shared. One App still owns the context, tree, common frame and renderer.

`ScreenContext::open_window` transfers a supplied Screen into a deferred request;
its opaque handle reports progress. This is separate from the bounded one-child
Hosted TODO recipe above and from the legacy scene-only child-window hook.
Closing one view retires its own capabilities. Reopening constructs a new view
while the explicitly shared experiment data survives. This is an unreleased
native source API; WASM and the dedicated headless UI worker refuse it explicitly.

## Current-source Screen construction and update

**Availability: unreleased source API, absent from published `0.274.0-beta`.**
The [Hello World counter](../../examples/hello_world.rs) uses a View as its
Screen. [TODO's NewTask modal](../../examples/todo/screens/overlays.rs)
implements the same `Screen::mount` hook explicitly. Install exactly one root under `cx.parent_node`, using
ordinary construction or `cx.mount(recipe)`. The real widgets belong to the
existing tree, so the Screen needs no placeholder Widget or returned borrow.

Legacy build-only Screens use the default `mount`, which reborrows the
context and calls `build` once for each construction. When both hooks are
implemented, App calls `mount`. A Screen must implement at least one.
Direct legacy `build` calls still return the implementation's borrowed widget.
App uses the root installed in the tree.

Each retained traversal calls `update` once for the active mounted base, then
each mounted modal bottom to top, after that entry's own construction decision.
A covered modal may project data, but gains no input or action eligibility.
The first traversal constructs the entry's root. The default
`take_rebuild_flag` returns `false`, so later traversals retain that root
until an entry flag or a screen-owned request calls for construction.
App queries the screen hook once even when the entry flag is set.
For a structural change to the base screen, call
[`request_screen_rebuild`](../../src/core/app.rs#L9142). To rebuild the
top modal, call [`request_modal_rebuild`](../../src/core/app.rs#L9171).
Use checked handles and narrow invalidation for property changes.
Perform structural changes at the construction or deferred boundary.

A screen that needs its own request flag can set it in `mark_rebuild` and
consume it in `take_rebuild_flag`. Code using either `mount` or `build`
can explicitly return `true` to rebuild every traversal.

A manually nested child is not another App-managed stack entry: its parent
explicitly forwards the supported lifecycle, input, pending actions, update
and rebuild requests once. A returned Screen remounts fresh concrete handles;
keeping its Rust object does not keep a removed widget alive. Existing child
native windows retain their surface-scoped scene and domain/teardown paths.
This API does not provide retained child-window attachment or transactional
restoration of an old root after failed construction.

## Current-source construction recipes

**Availability:** The Widget/Flex, GroupBox and ScrollArea recipes used here
are available in published `0.280.0-beta`. These APIs were absent from the
historical `0.274.0-beta` archive.
The [TODO footer](../../examples/todo/views/footer.rs) uses explicit
composition recipes. In the `0.298.0-beta` source checkout, [Independent Views](../../examples/independent_views.rs)
mounts an ordinary Flex, installs two views with `View::mount_under`,
and forwards the same action checkpoint once to each. One view's handler
publishes a value to the application owner and requests refresh through
the other view's notifier. That notifier identifies one mount.

At `Screen::mount` or the legacy `Screen::build` boundary, `cx.mount(recipe)` transfers the
supplied widgets into the same ordinary tree. `flex(Flex::row(), children)`
uses that configured Flex; it creates no extra wrapper node or layout owner.
`widget(value)` also accepts independently implemented external Widgets.
Ordinary Rust functions can return recipes as `impl Mount<Output = ...>`;
no component base class or registry is required.

The footer demonstrates the complete nested composition: a divider, wrapping
row, completion group, progress, three captions, flexible space and four
severity-qualified readouts. Only the eight mutable leaves call `capture()`.
Their owned handles stay in the footer view held by the Screen. Static nodes
return `()`, nested Flex outputs follow their children's tuple shape, and a
captured Flex returns `(WidgetHandle<Flex>, children_output)`. Tuples support
zero through eight children, with further nesting as needed.

For a named result or a loop, pass `build(|scope| { ... })` as a Flex's
children. It runs once after that actual Flex is installed; `scope.mount`
uses the same checked construction operation. It can borrow local inputs
and return an application-defined owned struct without exposing the layout's
tuple shape. The temporary scope cannot escape. TODO's `FooterView` names its
eight outputs and owns their projection while preserving the existing hierarchy.

The actual [System Gauges section](../../examples/showcase/tab_display.rs)
uses the same surface: a scoped loop constructs its first row and ordinary
tuple children construct NETWORK/GPU. The Screen retains five
`WidgetHandle<Gauge>` values and projects through `update_widget` with the
existing paint-only effect. Leaving/reentering follows its existing rebuild
policy; an old handle never binds to a newly mounted gauge. This is ordinary
Rust construction, not a dynamic collection runtime or a per-frame recipe.
All four Widget/Flex recipe types also support `with_z_order(i16)`, forwarding
the existing sibling placement unchanged. The last call wins, including
across `capture()` and `with_flex()`; default zero and tuple order remain.

Scoped construction and placement were also absent from `0.274.0-beta`.
A propagated build error uses the enclosing Flex's existing
candidate cleanup. An explicitly handled failed child is already removed,
and the closure may mount a following child normally.

The current-source `list_view(configured_list)` recipe consumes an ordinary
configured ListView and installs its existing closed ScrollArea/body/footer
assembly. It shares the instance's horizontal link and freeze with that real
ScrollArea. `with_horizontal_scrollbar(true)` enables the existing horizontal
scrollbar (the default is false); `with_flex` and `with_z_order` place the host.
Columns, source, policy, editors and `finalize_config` remain the caller's
existing configuration, rather than a second recipe vocabulary.

The [TODO task table](../../examples/todo/views/tasks.rs) explicitly finalizes
its configuration and captures a `ListViewMount<TaskSource>`. Its private Screen
uses `tasks.handle()` with `read_widget`/`update_widget` for the actual host.
For its existing body-only paint/layout invalidation, `tasks.body_node(tree)`
validates the original host and body and supplies an immediate node; it exposes
no body/editor mutation capability. Removal or replacement retires the captured
identity. The [Showcase List View](../../examples/showcase/tab_list_view.rs)
uses the uncaptured recipe without finalizing configuration or retaining new
handles. Both retain their existing providers, finite-viewport realization,
resident editors and scroll coordination. This additive adapter is also absent
from the published `0.274.0-beta` crate; direct construction remains available.

### Shared modal presentation in current source

The unreleased [`modal_frame`](../../src/core/composition.rs) recipe supplies a
compact neutral surface and heading around one ordinary body, returning that body's typed
output. It does not open a modal: the existing Screen/modal owner still controls
lifetime, dismissal, initial focus and restoration. TODO's
[`NewTask`](../../examples/todo/screens/overlays.rs) uses it with real inputs,
typed form values, validation and Cancel/Create Buttons.

Dialog and NewTask use actual ordinary Button widgets for their actions, including
the enclosing Theme's material, typography, states and focus. The frame supplies
the compact surface and layout; it does not select another button skin.

[`Dialog`](../../src/widgets/dialog.rs) shares that presentation and accepts an
explicit registry header icon. `with_destructive_button(key)` requires one exact
configured key; it returns `DialogAppearanceError::UnknownButtonKey` or
`AmbiguousButtonKey` for zero or duplicate matches. A destructive role changes
dialog-level emphasis such as the leading icon tint. TODO explicitly marks Delete and keeps Cancel as the default
Enter result. These additions are current-source APIs, absent from published
`0.274.0-beta`.

Use the existing tree's structural boundary for installation/removal, and
typed scoped access for later projection. Recipes are consumed once; dropping
their outputs does not unmount anything. A returned installation error removes
only the new candidate subtree through ordinary tree removal, preserving
pre-existing siblings. It does not roll back arbitrary mount-hook side effects
or catch invariant panics. Existing direct construction and specialized
required-role wiring remain available and unchanged. See
[the recipe API](../../src/core/composition.rs) and
[retained update guidance](data-and-update-patterns.md#current-source-update-a-mounted-widget).

## Model, provider and draft flow

The 72 fixtures have stable TaskId and ProjectId values, and civil due dates
relative to the local date at launch. `WidgetHandle<W>` identifies one concrete
UI installation, separately from domain identity. Views resolve NodeId only at
an immediate structural, focus, availability, action or composite-editor boundary.
TreeView focus testimony selects project scope;
ListView focus drives Actions. Double-click or Enter activation opens the
inspector for that TaskId. The initial screen has no fabricated row selection
or reserved empty form.

Project, status, date and case-insensitive search predicates combine immediately.
The task adapter confirms semantic sort requests from real headers and the Sort
command menu, and publishes the current order and revision. Typed dates,
priorities and completion values determine order; displayed captions do not.
[HAL-353](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-353-Provider-Authoritative-ListView-Sorting-and-Order-Projection.md)

The task list uses the EventLog composition principle, an ordinary ListView
with an application CellPainter, rather than the EventLog model. An immutable
presentation snapshot is derived with the provider's cells and order. Paint
consumes realized content and prepared completion/urgency facts, without domain
or data-source queries. Existing TextEngine lowering renders each resolved
string. Completed tasks remain readable and subdued; restrained row tones
express existing civil-date urgency. Real Checkbox, Choice and typed
DateTimePicker residents own cell interaction. Completed due dates show a
read-only Completed caption. Cell commits change only their corresponding
committed field and synchronize that field of a pending draft.

The contextual form uses TextField, ComboBox, Checkbox, ColorPickerField,
DateTimePicker, SpinBox, TagInput and TextArea. It edits a draft keyed by TaskId.
When the displayed task or draft is completed, all fields keep their values and
Completed is the only editable field. Unchecking it restores editing through the
existing deferred widget-availability operation. Project and Priority popups use
`PopupWidthPolicy::MatchTrigger`; the task name is shown once in the Name field.
Apply validates and publishes the full draft; Cancel restores committed values.
Apply, Cancel and the Unapplied edits indicator appear directly below Notes and
scroll with the form while a draft is pending. Double-click or Enter opens the
TaskId-bound inspector. It retains its target while selection and focus move.
Filtering out that task and ordinary row Escape close the form and preserve
unapplied drafts. A later selection alone leaves the inspector closed.
The original ListView and scroll owners remain mounted. Counts and progress
always describe committed tasks. Data is discarded on exit; there is no persistence.

The task ListView supports the existing multi-row selection policy. The
selection count comes from the ListView reducer. Focus drives the Actions
dropdown, activation opens the TaskId-bound inspector, and context commands use
their immutable invocation set. Cell editors act independently of row selection;
the application does not maintain a second selection set.

Mounted ComboBox values synchronize through the public post-route
`ScreenContext::with_composite_editors` operation. Search, inspector sessions and
New task use their own FormBinders; field callbacks retain typed writers rather
than Planner or widget references. Settlement drains owned values before commands,
releases the model borrow, then projects through checked `read_widget`/`update_widget`.
Widget callbacks do not mutate sibling widgets. Projection uses narrow effects: paint for
visual facts, layout for measured content/order, structure only for necessary
mount changes. There are no event-driven forced frames or a second UI loop.
[Runtime and frame lifecycle](runtime-and-frame-lifecycle.md)

### Keep an inspector mounted while switching records

Run the complete TODO application with `cargo run --locked --example todo`
from the repository root. Press Enter on a focused task or double-click its
name in the Task column to open it. Activating another task explicitly
retargets the form; changing selection or focus alone does not.

The [inspector source](../../examples/todo/views/inspector.rs) keeps construction
in `Fields::mount`: `scroll_area` contains a direct Flex row, `group_box`
contains its explicit body Flex, and the existing controls mount under that
body. The recipes bind those exact content roots before first layout. The
scroll host opts into horizontal overflow while retaining default vertical
scrolling. Ordinary projection does not rebuild or rewire these roles.

The [Screen owner](../../examples/todo/screens/home.rs) settles activation and
draft input after routing. `TaskForm` stores handles identifying tree-owned
widgets. On retarget, the outer form, sealed ScrollArea, content row, GroupBox
and body placement survive; only the old record's inner controls and writer
capabilities retire. Fresh fields have the new TaskId and a fresh binder.
An old handle cannot address the new record. Same-task Name projection uses
`set_text_field_text` on its existing TextField: equal effective bytes leave
caret and selection alone; changed bytes use the ordinary text replacement.
Supported resize preserves unaffected focus and drafts. Deliberate control
retirement instead requires fresh handles, including genuine Notes/Tags
replacement. Closing and reopening recreates the form; it is distinct from
switching records inside the retained shell.

The application owns the latest draft, validation, failed Apply retention,
successful Apply and Cancel. `FormBinder` transfers owned values at the
admitted phase; it does not decide validation or domain identity. Project and
Priority still synchronize through their protected post-route Choice owner.
Other specialized assemblies keep their own lower-level wiring; the stock
recipes do not introduce a general Forms runtime.

The recipes, horizontal option, `form_field`, `FormBinder` and checked
TextField projection are available in published `0.280.0-beta`. This exact
TODO consolidation is a later current-checkout example, not the release
archive's demo. Use the separate [published starter](getting-started.md#published-package-native-and-web)
for a registry application.

**Qualification (2026-12-10):** source `eba89b4fa9013a51998b9c4ea2ad0077920a5272`
passed separate external current-source resolution and all 46 TODO tests,
focused GroupBox/recipe checks and WASM compilation. Layout comparison kept
the four content roles and geometry at 320/140/320 logical pixels. The
hosted application checks cover routed keyboard activation, Choice, focus,
resize, drafts and Apply/Cancel. Date field/value projection was verified,
not an independently exercised picker interaction. Failed Apply was checked
through the normal owner/binder refusal path. These results do not claim
physical input, a full desktop session or new browser runtime coverage.

## Extending this structure

Put reusable composition beside its screen or view owner. Construct themes at
the App boundary, and keep resources with the application that packages them.
[Theming and density](theming-and-density.md)

Services that fetch or compute data remain separate from widget ownership.
Asynchronous producers publish synchronized data ingress for an authorized
update; they do not mutate widgets, start animations or demand frames directly.
[Data and update patterns](data-and-update-patterns.md)

Multiple destinations use explicit requests through the existing App navigation
owner. TODO demonstrates one screen, filtering and transient overlays; it does
not implement a navigation or asynchronous-services tutorial.
[HAL-232](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-232-Navigation-and-UI-Governance-Constitution.md)

## Toolbars with real controls and commands

`Toolbar::mount` creates the ordinary Toolbar → ScrollArea → content strip.
Add controls and `ToolbarGroup` children to the returned `content` node. The
tree owns their instances; resizing or wrapping does not rebuild them. Groups
wrap as complete units, while the actual ScrollArea keeps oversized content
reachable on either axis. `Scroll` is the default policy; `Wrap` packs groups
in declaration order. The default orientation is horizontal.

```rust,no_run
use halcyon::core::app::ScreenFrameContext;
use halcyon::core::widget_tree::NodeId;
use halcyon::runtime::actions::{ActionExposure, ActionRefusal};
use halcyon::widgets::text_field::TextField;
use halcyon::widgets::button::Button;
use halcyon::widgets::{MountedToolbar, Toolbar,
    ToolbarGroup, ToolbarGroupBoundary, ToolbarOverflow};

fn mount_commands(
    cx: &mut ScreenFrameContext<'_>,
    parent: NodeId,
    command: ActionExposure,
) -> Result<MountedToolbar, ActionRefusal> {
    let toolbar = Toolbar::new()
        .with_overflow(ToolbarOverflow::Wrap)
        .mount(cx.tree, parent);
    let parameters = cx.tree.add_child(toolbar.content,
        Box::new(ToolbarGroup::new()), None, 0);
    cx.tree.add_child(parameters, Box::new(TextField::new().with_text("Filter")), None, 0);
    let commands = cx.tree.add_child(toolbar.content,
        Box::new(ToolbarGroup::new().with_boundary(ToolbarGroupBoundary::Divider)), None, 0);
    let button = cx.tree.add_child(commands, Box::new(Button::with_text("")), None, 0);
    cx.bind_action_button(button, command)?;
    Ok(toolbar)
}
```

Pass the same qualified `ActionExposure` used by the operation's menu or
palette. Its provider publishes the Button's caption, mark and availability;
the Toolbar adds no callback or command policy. Ordinary value controls remain
unbound and retain their existing editing transaction. Use `with_axis` for a
vertical strip, ordinary `FlexParams` and spacers for explicit allocation, and
the returned `scroll` node to address the real ScrollArea through its existing
API. Transparent appearance and an optional attached edge support composition
inside an existing pane without adding another frame.

When a column gives the remaining space to a large data view, declare the
toolbar's natural cross size with `FlexParams::new(0.0, 0.0, 0.0)` on its
`toolbar` node. This prevents the parent from proportionally compressing that
band along with the data view. An explicitly constrained toolbar still keeps
overflow reachable in its actual ScrollArea.

## Authority and qualification scope

[HAL-003](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-003-Project-Structure.md) is Implemented and governs
the framework repository layout, not a mandatory application folder scheme.
The example preserves the Foundational
[HAL-002](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-002-Constitution-and-Architectural-Invariants.md)
tree/phase rules and Binding
[HAL-354](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md)
update ownership. [HAL-018](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-018-App-Framework.md) retains its
Draft status with separately binding scoped additions. This guide is
explanatory under [HAL-309](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-309-Documentation-System.md).

## Canonical TODO checkpoint (2026-11-29)

The local example passed 22 model/provider tests. Two focused App regressions
cover repeated inspector open/Cancel without further input and deferred date
availability, including stale release, preserved values/mount and fresh re-enable
under both admitted keyboard policies. These are current-source observations,
separate from the immutable registry qualifications below.

Later routed tests observed multi-row selection, exact count, focused-task
commands, draft preservation and the opaque modal in Light/Dark Metal frames.
The resident-row scroll correction was verified with native Metal captures,
Safari, and a standalone native window with 24 and 72 tasks. Keyboard and wheel
scrolling, stationary hover and returning to the initial rows preserved the
Due, Priority and Checkbox correspondence. These are scoped observations, not
new physical-input or maintainer visual acceptance.

A ready native Light window was observed at 1080 × 660 logical pixels and 2×
backing scale. Three successive enabled inspector open/Cancel cycles, a table
date interaction followed by inspector reopening, popup-first Escape, row
dismissal/reopening and retained pending draft were observed. A completed task's
form retained its actual disabled date. The final native checkpoint also
observed row reopening, completion 10 → 9, progress 42% → 38%, and fresh date
editing without changing the date. Earlier synthesized native actions did not
all visibly settle, and exact whitespace input was not delivered; full native
interaction acceptance remains open.

At DPR2, the desktop WebGPU entry populated its resident Choice/Date controls
autonomously after a genuine cold reload. Actual task selection, completed-date
refusal, row completion/reopening, corresponding counts/progress, re-enabled
inspector popup, date Apply to the application draft and application Cancel were
observed through the normal production update path. Light and Dark frames were
observed. The startup error panel stayed hidden; the optional favicon returned
HTTP 404.

The current browser observation delivered an off-menu pointer move between a
menu leaf's Down and Up. That gesture must cancel under the existing first-exit
contract; an ordinary uncancelled browser leaf click remains unqualified. Native
and browser observations use synthesized input, not physical input. The earlier
two Checkbox test failures retain their separately recorded, unknown-baseline
status. None of these observations establishes maintainer visual acceptance,
mobile coverage or a published release.

## Inspector refinement (2026-11-30)

A standalone native observation at 1080 × 660 logical pixels and DPR2 confirmed
72 tasks and the aligned Project/Priority popup edges. Two synthesized desktop
Cancel clicks did not visibly discard the draft; their event admission is unknown.
A subsequent retained App test at the same geometry exercised real mounted
controls through InputFusion and EventRouter. A complete inside press–release
restored the committed Priority and Project captions on Cancel, removed draft
actions, and preserved the unrelated task draft and row focus. A press that left
its button correctly refused activation. Apply published both edited fields.
This establishes routed behavior, not the outcome of the earlier desktop events
or new operating-system input or browser qualification.

The following dated observations are historical checkpoints of earlier
registry-template and local-source candidates. They retain their exact source,
platform and unresolved-boundary scope; they do not establish current TODO
visual acceptance or a new registry release.

## Earlier Choice-cell candidate (2026-11-29)

Both independently copied registry roots passed fifteen library tests and
locked native and WebAssembly builds. The source trees remain identical.
The new focused cases cover validated Priority commits, same-field draft
reconciliation, unrelated draft preservation and clearing/reopening the
application's current object without losing its pending draft.

A separate local-source copy displayed a ready 1080 × 660 Light native
window at 2× backing scale and Light/Dark desktop WebGPU frames at DPR1.
Synthesized browser input committed and cancelled real Priority choices,
retained pending Notes, exercised header settings hover/open/close, and
repeated 24 → 0 → 24 search and Work/Open/Today completion → 0 without
surviving cell editors. The complete DateTimePicker popup, including its
Cancel/Apply footer, remained visible outside the 300px task pane; routed
date selection, cancellation and application to the draft were observed.
The startup error panel stayed hidden and no WebGPU errors were reported;
the optional favicon request returned HTTP 404.

These runtime observations depend on unpublished local framework corrections
and do not qualify the immutable registry release. The corrected local App
uses HAL-328 §21's residual semantic operation after structural Escape declines.
Actual row Escape closed the task pane, and clicking the same row restored
its pending Notes draft. Editor/popup Capture retained first precedence.
Five focused App/session regressions cover the single callback, unchanged
widget focus, structural precedence, no-state fallthrough and stale/foreign
focus exclusion; this is not an application-global key handler.
Browser DPR2 qualification remains open after an observed canvas/backing-scale
mismatch. The natural-size popup fallback still cannot promise full visibility
when neither side fits. Full native interaction, the previously reported
Checkbox test failures, modal layering and maintainer visual acceptance remain
separate open boundaries. Per-option Choice icons and DateTimePicker cell
hosting are not delivered by this template.

## Local typed date-cell candidate (2026-11-29)

This successor is isolated from the copyable registry-pinned template sources.
It requires the unpublished HAL-391 §14 framework implementation; the registry
release does not contain `CellValue::DateTime`. Release and template admission
are separate from this local qualification.

Both local application structures have identical source and passed seventeen
model/provider tests and native/WASM builds. Due cells mount the real
DateTimePicker, using typed values and prepared urgency captions/colors.
Explicit cell Apply updates only the committed due date and the same field of
an existing draft. Cancel leaves committed data unchanged. The compact Bool
column uses the Regular theme's 16-unit intrinsic mark width and a real Checkbox
allocated to the complete 16 × 24 cell. The redundant in-content title is absent.

A ready native Light window was observed at 1080 × 660 logical units. In the
desktop WebGPU browser, synthesized routed input exercised date Cancel/Apply,
provider reordering and updated counts, preservation of a pending Name draft,
row Escape/reopen, Light/Dark popup rendering, Checkbox drag-out cancellation,
and completion of a one-row filtered result to zero. Empty/restored results
showed no obsolete editors. The five mounted DateTime owner tests cover all
five typed modes, validation, immutable mode refusal, equal-value sync,
prepared display, current identity, policy, retirement and offscreen custody.

The browser observed no boot or GPU errors; its optional favicon request was
404. An initial Checkbox witness hit the adjacent splitter and was not counted
as a successful completion test. The corrected witness used the cell interior
above the natural mark. The earlier DPR2 failure, full native interaction,
modal layering, previously reported Checkbox test failures and maintainer visual
acceptance remain outside this qualification. No release or wider platform
conformance is claimed.

## Earlier ordinary-form candidate (2026-11-29)

Both independently copied roots passed twelve library tests, locked native and
WebAssembly builds, and matching 0.2.127 Web export. Each resolved one local
application and 350 registry packages. Their generated lockfile checksum is
`02b6727e95c01b12030903fd51bce841d4c93066187c19e501c957ec6f2c01f2`;
the registry archive identities remain those recorded below.
The model, adapters and entry-point source are identical between templates.

A separate qualification copy, with only its framework dependency changed
to the canonical local source, displayed a fresh 1080 × 660 Light native
window at 2× backing scale. Its desktop WebGPU canvas rendered Light, Dark,
selected forms, pending drafts, empty results and a 960 × 600 layout.
Synthesized browser input exercised Name, Project, Priority, Color,
completion, estimate, tags and notes; Apply/Cancel, task association,
confirmed header/menu sorting, combined filters and search were observed.
The startup error panel stayed hidden, and no WebGPU errors were reported.
The optional favicon request returned HTTP 404.

That runtime copy includes the separately pending Bool-editor retirement
correction. Search changed 24 rows to zero and back; Work/Open/Today completion
changed one row to zero, without surviving completion editors. These results
do not qualify a corrected registry release. The specialized list renders
urgency icons and subdued completed rows; its provider tests
cover snapshot identity, confirmed revisions, appearance invalidation and
the existing registered icons. Native interaction, the modal layering
limitation and maintainer visual acceptance remain open. No physical-input
or wider platform qualification is claimed.

## Earlier Task Planner verification (2026-11-29)

The following receipts describe the preceding PropertyEditor-based candidate.
They do not qualify the current ordinary form or its visual acceptance.

The two independent copies each resolved one local package and 350 crates
from crates.io. Both generated the same lockfile with SHA-256
`02b6727e95c01b12030903fd51bce841d4c93066187c19e501c957ec6f2c01f2`.
The Halcyon and WASM Winit archives matched the checksums recorded in the
[registry qualification](getting-started.md#registry-qualification-2026-11-29).
Both locked native builds, WebAssembly builds and Web exports succeeded.
Eight model and provider tests passed in each copy. The provider test for
an empty query result checks the order revision and the withdrawn edit
capability, then verifies the restored order and a nonempty subset.

The build host was an Apple Silicon Mac with macOS 27.2 and Rust and Cargo
1.100.1. A fresh native 1080 × 660 window at 2× backing scale displayed
the compact toolbar and the populated initial task in Light. An earlier
single-crate run displayed both themes, and an earlier workspace run
displayed a selected row, its completion and the Work filter in successor
frames. A native dark capture of the current layout remains unverified.
The desktop WebGPU runs presented 1080 × 660 canvases at DPR 1 on an Apple
Metal adapter. Synthesized browser input exercised immediate combined
filters, header and menu sorting, theme changes, and both splitters. The
task list took over the inspector space when a search cleared selection.
Reactivating the same task restored its draft. Apply and Cancel both
removed the draft actions. At 960 × 600 the action group wrapped, and the
inspector remained available. Earlier runs exercised task creation and
deletion and row completion. Web export used the matching `wasm-bindgen`
0.2.127 CLI. The startup error panel stayed hidden, and the browser
reported no WebGPU errors. The optional favicon request returned HTTP 404.

Full interaction and visual acceptance remains open. In Halcyon 0.272.0-beta,
the ListView can retain interactive completion checkboxes from the previous
result after the provider reaches zero rows. In the observed empty result,
clicking a retained checkbox left the committed tasks unchanged. The New
task form receives input, and its panel can show underlying list text.
Coverage is limited to the observed browser interactions and
native window receipts. Successful browser color editing, the full native
interaction sequence, physical input, Linux, Windows, mobile, other browsers
and shared-memory WASM remain outside this qualification.

## Historical counter template verification (2026-11-29)

The previous counter templates were built from fresh standalone copies with their own
generated lockfiles. Cargo metadata confirmed that the single-crate copy
had one local package. The workspace copy had two, with one app-to-domain
dependency and a dependency-free domain. All external packages resolved
from crates.io. Both builds used `halcyon-rs` 0.272.0-beta at the packaged
revision in this guide's metadata, registry `winit` 0.30.12 on native and
`halcyon-winit` 0.30.14 on WASM. The release archive checksums matched the
[registry qualification](getting-started.md#registry-qualification-2026-11-29).

| Independent build | Model test | Native and WASM builds | Fresh lockfile SHA-256 |
| --- | --- | --- | --- |
| Single crate | 1 passed | Linked native binary and Web export | `8bc290c3b19f7b373363a206bf6a4343c5316b3665101a5520c30c621adda3e6` |
| Cargo workspace | 1 passed | Linked native binary and Web export | `7a76ea5fa76857f534ebb1e66854dbc2d57bc3600b470591e309a6d30f7b8112` |

The build host was an Apple M4 Max Mac with macOS 27.2 (26B123),
Rust and Cargo 1.100.0, and Xcode 27.2 (27B52). The native runs displayed
the 440 × 320 logical window at 2× backing scale. Each showed count 0
and a successor frame with count 1 after one window-local AppKit click.

Both locked WASM builds used CMake 4.5.0 and a verified local copy of
`wasm-bindgen` 0.2.127 for Web export. Python 3.9.6 served each app on
its own loopback port. In a headless desktop WebGPU browser, the Apple Metal
WebGPU adapter rendered both 440 × 320 canvases at DPR 1. Each showed the
first ready screen, `hello λ`
after a trusted keyboard sequence, **Option 2** after mouse selection,
and count 1 after one Button click. The error panels stayed hidden and
neither device reported WebGPU errors. Both browsers requested a favicon
and received HTTP 404.

This verifies the tested desktop paths with synthesized input. Native
text and choice interaction, physical input, Linux and Windows runtime,
mobile, other browsers and shared-memory WASM are outside this coverage.

## Independent components and a native consumer (current source)

The complete [Composition example](../../examples/composition/README.md) is a
local Cargo workspace with a reusable components library and a separate native
host package. Both depend on this checkout's Halcyon source; it does not change
the published-package template or historical qualifications above.

The host constructs a `DocumentEditor` through its public document/service port.
That composition object contains a reusable two-widget `Summary`, forming three
ordinary Rust levels without a framework Component trait. Widget handles and
topology stay private. The host supplies domain inputs, drains owned form outputs,
binds ordinary semantic commands and retires each declared root explicitly.

Initial construction runs in `Screen::mount`. Dynamic insertion, removal,
retargeting and candidate cleanup run in `Screen::flush_pending_actions` using
its existing `cx.tree` and a freshly resolved retained parent handle. The public
`ScreenFrameContext` can reborrow `cx.app`, that tree and the resolved parent for
the same constructor. `ScreenContext` itself has no `parent_node` field. There
is no new structural hook or whole-root rebuild: the scroll content role,
toolbar, root and established siblings remain mounted. `Screen::update` only
projects nonstructural values.

The example preserves independent drafts for two editors of one document and
tracks per-view projection progress separately from domain commit. Its actual
fallible service port refuses after candidate installation; cleanup removes only
the candidate. Fresh incarnations get new form storage/session identities, while
the document owner retains appropriate drafts and independent analysis jobs.
Controlled owner tests cover the compound retirement/failure/remount sequence,
late writers/results, seven-view partial progress and bounded transport. See the
example README for exact native run/test commands, limits and public operations.

The same Screen's lifetime is longer than its current mounted views. AppRoot
supplies no tree to ordinary leave callbacks: Composition drains owned form
outputs, retires view sessions and leaves subtree retirement to AppRoot. Its
document drafts/jobs and transport survive covering; return mounts fresh forms
for the retained selection. Public component removal borrows its owner mutably,
so checked wrong-tree refusal preserves cleanup ownership for a correct retry.

The same workspace also exposes `window_application()` and the ordinary
`window_composition` host example. Its primary and retained secondary are two
real native attachments of one App/tree. Explicit role slots keep forms, mounts,
draft keys and projection progress independent, while one private application
runtime owns Documents, document jobs and the globally bounded two-worker
transport. Closing one view settles its output and retires only that view's
sessions/previews; logical selection, durable drafts and document work survive
fresh reopen. The component library uses exactly the same public ports and has
no window knowledge. See the [two-window instructions](../../examples/composition/README.md#two-retained-native-windows)
for commands, receipt handling, global limits and the distinction between mounted
owner proof and actual native observation.
