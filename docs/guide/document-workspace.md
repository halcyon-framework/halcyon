---
doc-id: halcyon-guide-document-workspace
class: first-class
authority: explanatory-non-binding
halcyon-revision: 29388647dd6dc9e5bbea177c94b09425194b16c4
verified-at: 2026-12-26
governing-specs:
  - SPEC-HAL-407
  - SPEC-HAL-408
  - SPEC-HAL-409
  - SPEC-HAL-410
  - SPEC-HAL-420
---

# Switch documents without losing an edit

Type into a record, choose another view, then switch to a different
record. When you return, you want both the text and the view you chose.
The smallest useful design decision is where to keep those two values.
They have to survive the text field that displays them.

Use [Records Workspace](../../examples/records_workspace.rs) from the
`0.292.0-beta` source revision above. The examples here use native Cargo
targets with default features. Start in the checkout root.

~~~sh
cargo run --locked --example records_workspace
~~~

## Try the edit that is easiest to lose

Use the document tabs for **Record 1** and **Record 2**. The vertical strip
with **Details**, **Notes** and **History** selects a view of the current
record. The **Edit** and **Inspect** tabs at the top select groups of
commands. Watch the heading above the editor as you try each step.

| Action | Check |
| --- | --- |
| In Record 1, replace the draft with `Alpha`. Choose Notes. | The heading names Record 1 and Notes. The draft still reads `Alpha`. The committed value is unchanged. |
| Select Record 2. Type `Beta` and choose History. | Record 2 has its own draft and view. |
| Return to Record 1. Try to close its tab. | Notes and `Alpha` return. Close refuses the unsaved record. |
| Choose Apply draft, then close Record 1. | The committed value changes to `Alpha` before closing. Record 2 still has `Beta` in History. |
| Choose Reopen and select Record 1. | The reopened record has its applied value and its own view. |

This example keeps open and closed records in memory. Apply copies text
into the record. Reopen takes a record from the closed list. Restarting
the program starts a fresh session.

## Decide what should survive

Start with the complete data type from [`Record`](../../examples/records_workspace.rs#L76-L97).

~~~rust
#[derive(Debug, Clone, PartialEq, Eq)]
struct Record {
    id:        RecordId,
    caption:   String,
    committed: String,
    draft:     String,
    view:      ViewId,
}
~~~

One `RecordsWorkspace` implements `Screen`. It handles the callbacks that
Halcyon sends to this part of the application. Neither selecting another
document nor choosing Notes needs another screen on the stack.

| Lifetime | Storage in this example | What changes it |
| --- | --- | --- |
| While a record is remembered | `Record.draft`, `committed` and `view` | Editing, applying and choosing a view |
| While the workspace is open | `RecordsWorkspace.active` and the order of `records` | Selecting, reordering or closing a document |
| While the current editor is installed | `Mounted.editor` and `Mounted.input` | A successful replacement of that editor |

[`Mounted`](../../examples/records_workspace.rs#L369-L390) contains handles.
The widget tree owns the controls. Cloning a handle preserves the identity
of one installation without extending its lifetime. A new text field with
the same string has a different identity. Dropping a handle leaves the
control installed. [Checked access](../specs/SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md)
detects a later attempt to use a retired identity.

Here `editor()` is an ordinary Rust method that describes a piece of
the UI. For a more involved view you can group the returned handles and
its update methods in a struct. The application decides where to keep the
records. A database-backed version can call an application operation and
track its result independently of the visible editor.

## Process the old editor before switching

Suppose Record 1 is active. The field has emitted `Alpha`, the user chose
Notes and a request to show Record 2 is waiting. Changing `active` first
would put legitimate input on the wrong record. Every widget handle could
still pass its checks.

In [`flush_pending_actions`](../../examples/records_workspace.rs#L1344-L1396)
the workspace runs this sequence after input routing.

1. [Take the form values](../../examples/records_workspace.rs#L986-L1008).
   Move the pending string out of the binder. After the borrow ends, update
   the draft of the record that supplied the field.
2. Consume the pending view choice. Notes belongs to Record 1.
3. Validate a pending reorder against the current sequence of IDs. A stale
   drag must not reorder a list that changed underneath it.
4. Accept the document choice. Record 2 now supplies both the view and the
   initial draft for the next editor.
5. Update the affected controls and replace the editor if needed.

The view and document selectors each supply a pending choice. This order is deliberate
application policy. If every activation has an independent effect, use
[ordered commands](local-commands.md#2-try-add1-double-and-reset-in-different-orders).

### What if Close arrives first?

A qualified action can run before the ordinary screen callback. In
[`execute_action`](../../examples/records_workspace.rs#L1302-L1342), the
workspace takes pending edits and the view choice, then checks the action
again against its original `RecordId`. This prevents a just-edited record
from looking clean. The tab's Close button carries an explicit target, so
closing a background tab never requires selecting it first.

| Observation | Application response |
| --- | --- |
| Apply targets a different open record | `ActionRefusal::BlockedContext`. Keep the active record untouched. |
| The target has already closed | `ActionRefusal::ObsoleteLifetime`. There is no live record to edit. |
| The subject carries a different Rust type | `ActionRefusal::InvalidRequest`. Fix the caller. |
| Close reaches a record with unsaved changes | Keep it open and show the refusal. |

For a useful debugging exercise, log the target ID at the time you request
an operation and again where you apply it. Logging only the currently
selected tab hides this entire class of mistakes.

## Replace just the editor

[`work_area_content`](../../examples/records_workspace/presets.rs#L379-L419)
installs a row with a view selector and an ordinary flexible column.
That column is the slot. Its only child is the editor root.
[`editor()`](../../examples/records_workspace.rs#L513-L534) describes the
next column and returns its root handle and an optional input handle.
With no open document it has a heading and no input.

Here is the replacement in
[`RecordsWorkspace::project`](../../examples/records_workspace.rs#L1223-L1237),
called during settlement.

~~~rust
(mounted.editor, mounted.input) =
    replace_single_child(tree, &mounted.body, &mounted.slot, &mounted.editor, editor).expect("checked editor replacement");
~~~

The three handles answer three different questions. Which layout owns the
slot? Which slot is changing? Which editor do we expect it to contain?
The check protects a new occupant even if a stale operation arrives with a
perfectly valid parent.

On success the old subtree retires. The slot, selector and other siblings
keep their identities. The text comes back because `editor()` reads the
record's draft. Focus, caret position and selection do not transfer through
this operation. When you only need to change a caption, use
[a checked property update](data-and-update-patterns.md#follow-one-write)
and leave the editor installed.

The example asserts the fixed editor topology with `expect`. For a dynamic
target, distinguish a retired handle (`ReplaceError::Access` containing
`RetiredMount`), unexpected structure (`InvalidSlot`) and refused construction
(`Mount`). Publish new handles only on success. A returned installation
failure cleans up the candidate while the previous child stays installed.
A model decision made earlier still stands. Keep track of what is actually
on screen before accepting input for a new subject. See the same program's
[fallible command-band switch](../../examples/records_workspace.rs#L1034-L1068)
for a branch that retains the preceding selection on refusal.

## Make one change

In a working copy, append `"Audit"` to the end of `VIEWS` in
[the workspace](../../examples/records_workspace.rs#L74).
Run it again. Choose Audit for Record 1 and Details for Record 2.
Switch documents twice. Each record should remember its own choice.
Audit uses the same editor with a new heading. The example derives view IDs
from positions in that array, so inserting among existing entries would
renumber subsequent views. Use stable application keys if you persist them.

## Check the failure paths

~~~sh
cargo test --locked --example records_workspace
cargo test --locked --test composition_tests replace_single_child
~~~

In [the workspace tests](../../examples/records_workspace/tests.rs),
`apply_freezes_current_record_and_preserves_explicit_close_and_pending_view_ownership`
submits an edit and both choices before one flush. It also checks the wrong
target. In [the composition tests](../../tests/composition_tests.rs#L1843-L2056),
`replace_single_child_partial_capture_failure_retires_only_candidate_once`
checks cleanup when the new subtree cannot be captured.

At the pinned revision the native example compiled and both test groups
passed on macOS arm64. The table at the top is a manual exercise.
The storage and Close rules are example policy (authority **none**,
implementation **implemented**). These framework operations have
**binding** authority and are **implemented** in the cited scope.

| Operation | Contract | Source |
| --- | --- | --- |
| Differentiate document and view tabs | [HAL-420 sections 1–5](../specs/SPEC-HAL-420-Tab-Strip-Composition.md) | [`MountedDocumentTabs`](../../src/core/composition.rs#L1344-L1349) |
| Receive editor values before commands | [HAL-409](../specs/SPEC-HAL-409-Application-State-and-Communication.md) | [`FormBinder::bind`](../../src/model/form_binder.rs#L517) |
| Replace one child at settlement | [HAL-408 section 24](../specs/SPEC-HAL-408-Component-Composition-and-Lifecycle.md), [HAL-410 sections 3–4](../specs/SPEC-HAL-410-Application-Screen-and-Window-Integration.md) | [`replace_single_child`](../../src/core/composition.rs#L2123-L2180) |

Continue with [results that arrive after a switch](background-jobs.md)
or [independent editors in two windows](multi-window-editors.md).
