# SPEC-HAL-423: Workspace Presets

**Author:** JC
**Date:** 2026-12-11
**Revision:** 3; canonical registration 2026-12-12; bounded technical adoption 2026-12-19

**Status:** Accepted, sections 1–5, for the initial application-owned named
arrangement in the connected Records Workspace, within the HAL-404 native
primary base Screen profile. Uses HAL-408 §§25–27, HAL-267 §§18–19 and
[Bar Customization](SPEC-HAL-422-Status-Regions-and-Bar-Customization.md) §§2, 5–6.
No docking, new runtime workspace authority or expanded platform claim.

## 1. What a preset is

**INV-HAL423-PRESET-OWNER.** `WorkspacePreset` is an application-owned named value describing how
one working area presents itself. A `WorkspaceSwitcher` is a small
application composition using an ordinary trigger and choices. It
reflects the current accepted preset identity and offers named presets,
capture of the current arrangement under a new name, and restore of
the authored default. It owns neither the arrangement nor the data
shown in it.

| Field | Meaning in the initial slice |
| --- | --- |
| `PresetId` and display name | Stable key and a human-readable name. Renaming does not change the key. |
| Pane preferences | Existing owner-qualified panel visibility, supported auxiliary side/collapse, and settled `SplitPaneRatios`. |
| Bar preferences | Visibility and pin choices keyed by presentation identity. Order follows the current authored bar. |

**INV-HAL423-DECLARATIVE-VALUE.** Use the application's stable pane and bar keys. Do not save WidgetTree
node IDs, mount handles, action tokens, active popup/drag state, or
measured widget coordinates. The first slice does not include open
documents, active editing tool, selected records, filters, editor
contents, or navigation history. It is neither session recovery nor a
new document format. Choosing a preset cannot affect another window
or workspace instance unless the application explicitly targets it.

## 2. Capture and apply

**INV-HAL423-SETTLED-CAPTURE.** Capture reads settled preferences from the owners in the current
working area. For splits, capture the settled axis preferences and
admitted placement, not a drag preview or the result of clamping
against the current small window. A name conflict reports refusal
through the app's normal form semantics. It does not overwrite the
existing preset without an explicit substitute operation. The default
is app-defined and remains available. Capture adds a new named value without
changing the last accepted Apply/Restore identity. Trim the submitted display
name, refuse an empty or already present exact name (including the default),
and retain the entered name on refusal. A successful capture does not mutate
other saved values.

**INV-HAL423-QUALIFIED-APPLY.** Apply takes an explicit preset identity and qualified working-area
target. The application resolves the value first and prepares the
whole presentation against the current owner inventory. Validate
unique keys, accepted axis/placement and finite ratio bounds, supported
bar identities, and ordinary retirement/interaction constraints. Apply
the single current-catalog normalization rule in Bar Customization
section 2 (INV-HAL422-CATALOG-ORDER, INV-HAL422-REQUIRED-ADMISSION,
INV-HAL422-UNKNOWN-KEY-RETENTION). In particular a still-offered disabled exposure is not an
absent entry, and new optional entries receive authored defaults
independently of the currently displayed arrangement. A malformed
value or an unresolvable required placement refuses the request.

### Prepare, then publish in one owner update

**INV-HAL423-ATOMIC-PUBLICATION.** The Screen composition that owns the working area is the coordinator.
It prepares one application value for the new active preset,
normalized bar preferences and replacement branch mounts. It does
not make individual successful preparation steps visible. For this
slice the affected branches are ordinary dynamic branches under their
existing retained Flex parents, not arbitrary sealed owner subtrees.

1. Resolve the current targets and compute the full desired projection
   without writing live preferences or retiring old mounts. Identify
   exactly which mounts are replaced, retained or removed. If a
   required draft or interaction state cannot be preserved by its
   current owner, refuse here. Do not settle a domain draft or split
   preview by implication.
2. In the same ordinary Screen update, prepare fallible replacement
   branches under their current live parents with the admitted
   `try_mount_flex_under` path. Keep the old branches mounted and the
   old projection authoritative. Use effect-free preparation for
   candidate registrations. On a replacement split, seed the settled
   pair with `SplitPaneRecipe::with_preferred_ratios`; qualify any
   required side/collapse difference on the staged mount through
   `request_split_pane_placement` before publication. This does not
   add a mounted ratio setter. A change to a live bar prepares its
   new controls first, without hiding old ones or writing the preference.
3. If any mount, binding or admission fails, retire all prepared
   branches and candidate-owned registrations using their checked
   owners. The old arrangement, active preset, drafts and unaffected
   mounts are unchanged. There is no intervening layout, paint or input
   publication for the candidate.
4. With all fallible work finished, commit the prepared projection and
   active preset together at this Screen update boundary. Retire only
   the previously qualified superseded ordinary branches through their
   existing owner path. The current handles must still resolve, and
   there must be no remaining fallible preparation or external effect
   after this publication decision. The first layout, scene and input
   see the complete new arrangement. Do not use a whole-Screen
   rebuild, generic rollback service, or individually published setters
   to meet this guarantee.

**INV-HAL423-RETAINED-PEERS.** Unchanged split and bar mounts stay put. Existing ordinary mounted
placement outside preset replay is unchanged. Changed branches may
recreate their own widgets; their application-owned records, open
working items and drafts do not acquire a new identity. **INV-HAL423-SAVED-INDEPENDENCE.** Manual changes
after an Apply update the working arrangement and do not overwrite
the saved preset. The switcher identifies the last accepted Apply or Restore,
not a claim that today's manually adjusted arrangement still equals that value.

## 3. Ownership and storage

**INV-HAL423-APP-STORAGE.** The application owns the preset collection, naming, current identity,
default choice and any persistence or versioning. The framework owns
the existing placement, layout, input and mount behavior. A saved value
uses neither callbacks nor object references. Persistence can be
round-tripped by an ordinary app store without introducing a global
store, storage backend, or configuration format in Halcyon.

Use ordinary menus and forms for the switcher and capture. It is
independent of bar customization, whose scope is a single bar, and of
document/view tabs, whose scopes are open items and their content.

## 4. Acceptance

- Capture two arrangements with different live bar/filter-control
  visibility and the same two open items. Move the actual inspector
  using supported placement and settled ratios. Apply both arrangements
  and restore the default while an item has an unsaved draft. Observe
  the original item and draft after every change, and the correct
  identity in the switcher only after settlement.
- Capture during a split preview and show that the saved record contains
  the settled preference, not the temporary screen extent. Widen a
  previously clamped window and observe the original preference.
- Try a malformed value, an unavailable optional entry, and the same
  preset against a mismatched working-area target. Refusal leaves the
  prior arrangement and current identity unchanged; an omitted optional
  entry never mutates the saved record.
- Force a real refusal while preparing the replacement split branch
  after a bar change has prepared. The original bar projection, open
  document, unsaved draft, prior active preset and unaffected mounts
  all remain current, and no staged mounts or registrations survive.
  Retry with both branches admitted and observe one complete publication.

Tear-off, drag docking, cross-window workspace migration, synchronization,
document recovery and a general storage engine remain outside this slice.

## 5. Bounded retained implementation

The initial consumer is an application composition, not a framework-wide
`WorkspacePreset` store or fixed widget. The live working-area target is
qualified separately from the saved ID by the exact current workspace mount
and its ordinary Screen/provider. The current preset name is a passive
projection of the last accepted identity; menu activation issues a request
rather than eagerly changing selection. Use an ordinary name form and explicit
Capture action. Restore Default applies the authored default by the same path.

**INV-HAL423-PREPARED-BARS.** Use HAL-422 §6 to prepare all affected real
bar groups before the replacement split. The existing catalog resolution is
the sole normalization rule. Capture stores copies; an omitted unknown
optional item is not deleted. Every still-visible peer mount remains live.
Application namespacing of bar and pane identities does not change HAL-422's
bar-local item identity.

**INV-HAL423-SPLIT-SETTLEMENT.** The current owner reads the exact live
`SplitPane::preferred_ratios` and `placement`. If the full desired pair and
placement are unchanged, keep the branch. A changed replay replaces only the
ordinary split branch beneath its stable Flex parent, using §§25–27 of
HAL-408; ordinary manual side/collapse changes continue via the retained
HAL-267 path. Before replacing, refuse an active resize or any other
unpreservable interaction of that branch. The read-only
`SplitPane::is_resize_active(&self) -> bool` is exactly whether the existing
resize transaction is active; it does not cancel, commit or expose its
preview. Capture is permitted during that transaction.

A record editor in a replaced branch is seeded with the already-owned exact
current draft after ordinary input drain. When a live ordinary TextField can
have an unrepresentable active IME composition, use its existing HAL-383 §9
read-only capture refusal before branch replacement; no deferred handoff
candidate is counted as a qualified editor. Recreated ordinary controls
retain their application record/view/value identity; focus/capture retirement
uses the existing owners, not synthetic restoration or a domain Apply/Cancel.
No cursor/undo snapshot persistence is introduced.

Prepare the replacement and all bindings with the old branch still live.
Request necessary candidate placement only after the remaining fallible
branch preparation and bar qualification have succeeded. The existing scoped
availability owner must settle the request for the exact new split and its
two children before dependent Layout or input; no later application operation
may invalidate that qualified candidate between decision and settlement.
Publication means the existing owner cut as a whole, not successful queueing.
If preparation refuses, only candidates retire; no pending request for a
candidate may become live. Keep the existing ordinary placement owner; no
mounted ratio setter or new phase.

**INV-HAL423-REFUSAL-PRESERVATION.** Verify the real failure of a branch
preparation after new bar controls and registrations are prepared; no
previously accepted bar, split, preference, identity, record or draft is
retired or changed by the refusal. Successful retry publishes the complete
projection once. Qualify this with the existing attached native-primary
Records Workspace input/scene witness, using real named selections, saved
arrangements, supported placement/resize, draft, command, local customization
and reachable required controls. No disconnected mock or all-Screen rebuild.
