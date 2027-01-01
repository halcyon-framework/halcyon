# SPEC-HAL-391 — Cell-Integrated Editor Chrome

**Status: ADOPTED / ACTIVE / BINDING — 2026-11-16, direct JC approval**\
**Date:** 2026-11-15\
**Scope clarification:** 2026-11-16 — JC: substrate-wide cell-hosting capability, not a ListView-only enhancement. §13 records the adopted mechanism and narrow closed-scope reconciliation.\
**Design intent:** JC — an editor in a cell occupies the cell; the cell edge is its frame.\
**Authority:** Direct maintainer approval for the framework-wide substrate capability and its implementation.\
**Implementation status:** Implementation and evidence are required by §13; this status change alone proves no runtime or visual acceptance. JC's acceptance of actual pixels remains open.

## 1. Purpose and status of requirements

This SPEC specifies a reusable cell-integrated presentation contract wherever qualified consumers of flat or hierarchical tabular substrates mount actual editor/control widgets. It does not belong to one named table widget. The genuine Showcase **List View → Choice** cells displaying Alpha, Beta, Gamma and Delta are the first visible acceptance case, not the product-scope boundary. The inspected baseline insets each ComboBox and draws its rounded input frame inside the cell. The adopted result extends to the cell edges, with the cell's border/separator/focus edge as the only exterior frame.

The adopted result is a change in embedding presentation, not a global restyling of TextField or ComboBox and not a substitute implementation of their editing behavior. Standalone controls retain their existing appearance and semantics.

“MUST”, “SHALL” and named invariants below are binding within the adopted scope. §13 supersedes the earlier unresolved carrier/adoption alternatives; historical observations and their hashes remain historical. Source observations and adoption do not prove completed conformance, runtime tests, native/WASM pixels or JC visual acceptance.

## 2. Scope

### 2.1 Qualified consumers

The adopted contract applies across accepted flat and hierarchical tabular cell-hosting paths. ListView, PropertyEditor and TreeView are current source-qualified consumers with real editor mounts (§3.2); they are not an exclusive list of consumers to which the contract may apply. Consumer readiness determines which existing embeddings can implement the contract, not whether another tabular consumer belongs to the product scope.

A particular consumer/family is ready for implementation only after identifying its accepted cell-allocation owner, actual WidgetTree mount and lifetime, lawful presentation-delivery path, current editor-state source for one cell edge, and existing hit/clip/overlay contract. A geometry projection alone supplies none of the missing hosting authority. A future or currently non-hosting consumer needs its own accepted hosting contract before mounting widgets; this RFC neither grants that capability nor excludes it permanently from the shared presentation contract.

This is an opt-in selection by the qualified cell host for each embedding, not an application runtime feature flag. It does not require every raw/text/read-only cell to become a widget, and it does not introduce factories or widget IDs into a geometry substrate. The current readiness inventory and unresolved delivery gates are explicit in §§3.2 and 6.

The mode applies to a **particular qualified embedding**, not to every instance of a widget type. A standalone TextField beside a table, a popup's own contents, a toolbar ComboBox and an unrelated descendant remain standalone unless independently qualified. Mere ancestry inside a table is not eligibility.

This proposal does not change:

- Cell values, resolver results, validation, edit triggers, commit/cancel policies, permissions or callback order.
- Row/column topology, selection semantics, column resize authority, virtualization or native/WASM input policy.
- Text shaping, fonts, density, control text sizes, caret/selection/IME, Undo/Redo, motion eligibility or timing.
- WidgetTree ownership, framework Focus/Capture, popup/overlay authority or renderer custody.

### 2.2 Control families

| Family | Proposed cell presentation | Qualification required before implementation acceptance |
| --- | --- | --- |
| TextField | Full cell editing surface; cell-owned exterior edge; existing text/caret/selection presentation inside. | Text viewport, focus/capture, selection, IME, history and clipping. |
| ComboBox | Full cell shell and trigger surface; content and arrow remain internally laid out; no independent outer or joined-popup frame inside the cell. | Editable/noneditable modes, tree-owned editor child, resolver states and popup anchoring. |
| SpinBox and other whole-surface numeric editors | Full cell shell; retain internal value viewport and button/step affordances. | Exact family owner, composite child/session, hit zones and numeric result transaction. |
| Checkbox, a color swatch and similar intrinsic affordances | The cell owns the exterior frame and cell-level focus cue; the actual checkbox box, check mark or swatch retains its natural geometry. | Intrinsic geometry and widget interaction cues; no stretching a checkbox into a text input. |
| Other compound editors | No automatic adoption from a name or shared painter. | Explicit family review of all shells, children, triggers and overlays. |

Supporting this contract in a shared input painter does not by itself qualify every caller. An unsupported embedding remains explicitly unqualified for runtime integration until its own readiness gates pass; it is not removed from the substrate-wide contract. It must not be advertised as integrated while silently painting a standalone shell.

The current shared default factory creates **TextField** for String, Integer and Float values (`src/widgets/cell_editor_factory.rs:122–150`), not SpinBox for numeric values. Naming SpinBox in this contract does not replace those current editors, create a new numeric mount path, or qualify every compound family automatically. Intrinsic marks such as a Checkbox box, color swatch or TreeView disclosure retain their accepted natural geometry; their enclosing cell surface and edge must not be confused with the mark itself.

## 3. Source-qualified starting point

The following original observations and §3.1 identities are preserved from the 2026-11-15 draft, including then-unfinalized browser work. They are historical inspection anchors, not assertions that every file hash or line number remains current. The 2026-11-16 scope qualification is recorded separately in §3.2.

| Owner | Inspected source and observation |
| --- | --- |
| Showcase composition | `examples/showcase/tab_list_view.rs:53,114–119,222–238`: Choice has a 120 logical-unit column, real Alpha/Beta/Gamma/Delta options and `set_column_combo_options`. It is not PropertyEditor or an HTML control. |
| ListView child allocation | `src/widgets/list_view/body.rs:446–498`: Layout publishes the current choice-role manifest; `padding_x` is applied to both outer X edges when constructing `CompositeChoiceRole.rect`. The comment identifies installation/synchronization at the next ordinary Phase 2 cut. |
| Cell layout | `src/engines/cell_mechanics/mod.rs:1328–1353`: layout consumes established mounted/readiness facts and the matching role rect, applies tight constraints and sets the actual child rect. It does not create the editor during Layout. |
| ComboBox shell | `src/widgets/combo_box.rs:1629–1778`: the host paints theme-resolved outer border, inner edge and fill, including a separate joined-popup path, followed by its arrow affordance. Resolver-state fills carry semantic information. |
| Shared input shell | `src/widgets/text_field.rs:3649–3717`: `paint_input_surface` paints rounded border, inner edge, fill and optional emphasized ring. Its own comment leaves geometry and Focus/Capture authority with the caller. |
| PropertyEditor cell cue | `src/widgets/property_editor/body.rs:733–875`: cell painting suppresses content/focus in editor or Checkbox cells because the child currently supplies its presentation. `is_edit_cell` includes the post-exit, pre-unmount CMS interval. The ordinary cell focus border is emitted at `LAYER_FOCUS`. |

Thus removing only ListView's horizontal padding would leave the nested rounded shell. Removing only the widget's frame would leave the inset allocation and could remove the only focus/capture cue. The proposed change must coordinate allocation, shell presentation and the cell edge in the same qualified embedding.

### 3.1 Inspected source identities

These identify the original source used for the RFC, not a current or accepted implementation manifest:

| Path | SHA256 |
| --- | --- |
| `examples/showcase/tab_list_view.rs` | `53c8dde8ff7bc9426dafc714ebdb67a6e8d8d6f7d4126e120170ce3e42ed573f` |
| `src/widgets/list_view/body.rs` | `8f9fcae0850f3ceea24ccddaa20de9028a8f293a7b28341b275a4732756bdb66` |
| `src/engines/cell_mechanics/mod.rs` | `c9334774d2134e7f8f3b9eaa7ac2ffb1f72357425721372235ac8c0fac7b2741` |
| `src/widgets/combo_box.rs` | `1968c8163654140d354190f7819d202cc16f076c74c4ea718e8b9e4421c5692a` |
| `src/widgets/text_field.rs` | `b6b4f19982a3884083acbe662dd08094d895811febfcea333132ee6b21dd64b4` |
| `src/widgets/property_editor/body.rs` | `2adc4362dd93798d4d44d2f81294c7b16022fbc21986c4bc16a53548a04c82a5` |

### 3.2 Current substrate and consumer readiness — 2026-11-16

This inventory was inspected at HEAD `52c63c10cc94879bfad4d46c77af8269c3e13f7a` with the existing working changes preserved. “Hosts today” describes the actual source, not acceptance of CellIntegrated presentation. No current path below implements this draft's mode.

| Layer / consumer | Actual geometry, hosting and presentation path | Readiness and exact boundary |
| --- | --- | --- |
| Flat `TabularSubstrate` / `tabular_view` module | `src/widgets/tabular_view/mod.rs:346,2635–2766`; `cell_content.rs:33–48` copies the cell rect into `CellContentProjection`. A Widget implementation exists: its layout ignores child input, its paint draws separators, and its event handler is a no-op. | A cell-geometry/projection source, not an existing general editor mount. No separate live `TabularView` widget host was found in this module. Do not infer a hosting API from the module name or the Widget implementation. Preserve its sealed topology and rect identity. |
| `HierarchicalTabularSubstrate` / `SharedHts` | `src/engines/hierarchical/mod.rs:8–10,61–79,102,146–148`: topology/geometry/virtualization/realization and the shared handle publish row/column geometry. | Not a WidgetTree host, renderer, presentation-state registry or editor factory. Flat ListView also currently consumes this shared machinery through CMS; flat versus hierarchical display is not a reason to duplicate the contract. |
| `CellMechanicsSubstrate` (CMS) | `src/engines/cell_mechanics/mod.rs:72–161,248–347,1328–1353,1497`: existing role manifests, phase-qualified composite work, Bool/Choice pools, edit session/current mount and factory; Layout consumes ready choice mounts with the published role rect. | Shared mounting/session mechanics above geometry, not another topology or cell-rect authority. This is a candidate common delivery seam, not permission to give HTS widget-host responsibilities. |
| ListView | `src/widgets/list_view/core.rs:116,236–239`; `body.rs:428,446–498,609`: CMS/factory, resident Bool and qualified Choice paths. Choice Layout publishes its role, then existing Phase 2 installs/synchronizes it; lines 462 and 475–490 add the exterior horizontal inset. | Real Bool/Choice hosting today; first visible acceptance is the genuine Choice column. No general on-demand TextField/SpinBox edit-session path was found in this consumer. Keep the closed composite; do not invent external widget injection to generalize presentation. Its current row selection/focus paint is not already a universal editor cell-edge resolver. |
| PropertyEditor | `src/widgets/property_editor/property_editor.rs:222–223`; `body.rs:383–406,733–875`: CMS/factory, resident Bool and session editors; snapped cell slots, content and focus paint are consumer-owned. Lines 750–778 include the post-exit/pre-unmount editor; lines 863–875 suppress the body cue when a child supplies it. | Real shared-factory editors today. Integrated edges must reconcile that suppression and exact allocation/edge geometry without a missing transition cue. Band/read-only cells do not become editors. Current numeric editors remain TextField. |
| TreeView | `src/widgets/tree_view/tree_view.rs:261–262,511`; `body.rs:631–677,906–939,1412`: CMS/factory and CellSource, real edit-session reconciliation and edit entry; current selection/focus paint is row-wide. | Genuine additional hierarchical editor host. Its row cue is not a cell-edge Capture cue. Consumer/family qualification must specify the integrated cell edge while preserving existing row behavior. Do not assume PropertyEditor's resident Bool path exists here: no `reconcile_always_mounted_editors` call was found in TreeView. |
| Shared default editor factory | `src/engines/cell_source/mod.rs:400–431`; `src/widgets/cell_editor_factory.rs:67–150`: existing Bool create/sync, Choice create/owner-qualified sync and general editor construction. General construction currently covers TextField, ComboBox, ColorPickerField and KeybindEditor according to value kind. | Reuse this real factory and current consumer mount paths. The factory is not a new public user-injected widget factory. Read-only/Badge and Bool special handling are not automatic whole-surface editor mounts. Each actual family needs shell/edge/overlay qualification. |
| Legacy `List` | `src/widgets/list.rs:1–18,53–57,833`: a real flat TabularSubstrate consumer with row selection and paint. No CMS/CellSource/editor-factory mount was found. | Substrate use alone does not qualify cell-integrated runtime behavior. New cell-widget hosting would need its own accepted contract first. |
| Similar names without the cell-host contract | `src/widgets/flow_grid.rs:1–24` is wrapping child layout; `src/widgets/readout.rs:455–465,1003` contains readout/status display types; `src/widgets/navigator/navigator.rs:1–5` explicitly does not use TabularSubstrate. | Neither “grid/table” naming nor arbitrary child layout establishes domain-qualified tabular editor cells. No general editable DataGrid/TableView/Spreadsheet host was found by the source inventory. Future names in comments are not implemented capabilities. |

For this inspection the shared seams were `cell_source/mod.rs` SHA256 `23e0d520011a5d9d06c5dd453f5d8cbab55ea35a6572cb4989b330998baa0c91`, `cell_editor_factory.rs` `ed2531e1f845f611d944a01aaa986cb5aa6011b56be60930b74c55421e97bc5a`, `tree_view/body.rs` `518d841e3a4326b7f16333d225c2ff3bef37a9ee81604f9cffedccaedfd00337`, `tabular_view/mod.rs` `c6a62190dc83960994c1f2246269db02fcd4c12d72505ba7ebb78b77cf9f9dea`, and `engines/hierarchical/mod.rs` `58de4c2ae77f56bca113e0bd0ec8a111db8122d8eb5b3eff4bf5e0e6dbf1956d`. Current TextField was `6778a1f0b652674693b1c6539ae8666243e4ea4f8bae844b629d9b2a5394543e`; the original §3.1 TextField hash is retained as history.

### 3.3 No transfer between geometry and hosting owners

The existing geometry owner publishes cell allocation; the qualified consumer/CMS mount path associates it with a concrete resident editor; the widget paints its semantic interior; the consumer paints the single exterior cell edge from current qualified facts. These are separate responsibilities even when one consumer currently holds a CMS handle. Presentation selection must not add a second rect, turn `CellContentProjection` into an editor factory, store WidgetTree state in HTS, or reinterpret a plain cell as an editor. A raw substrate consumer cannot become a hosting consumer merely by selecting the proposed presentation value.

## 4. Visual and geometry contract

### 4.1 Full cell surface

For a valid, realized cell hosting a qualified whole-surface editor, let `C` be the current cell rectangle published by its accepted geometry owner, in the coordinate space expected by the existing child-layout path. The editor's outer allocation and surface are `C`: no additional external X or Y inset, gap, margin, rounded shell or inner border is introduced by the embedding.

`C` must come from the existing cell/content projection and column-slot/row geometry owner. It must not be reconstructed by the editor from row indices, visible labels, a screenshot, the root/window size or a cached prior frame. This proposal does not redefine the substrate's `CellContentProjection` or create a second content-rect derivation rule.

For the Showcase Choice column, the visible result is Alpha/Beta/Gamma/Delta in full-width, full-row-height editor surfaces reaching the grid edges. There is no separate rounded rectangle floating inside each Choice cell. Column width, row height, text size and density remain those authored by the original Showcase and theme.

### 4.2 Exterior frame versus content padding

The cell owns the visible exterior frame. In integrated mode, the embedded whole-surface widget does not paint its standalone outer border, inner edge, exterior shadow/halo or independent rounded focus ring. Suppression includes every equivalent shell path, including ComboBox's joined-popup shell; suppressing only the closed-state painter is insufficient.

The widget continues to paint its semantic fill and content. Fill covers the surface up to the cell edge under the cell's existing clip and edge composition, without erasing the grid edge. No artificial rounded cutouts or body-colored strips may expose a gap at corners. The grid remains rectangular except where an independently accepted enclosing-grid boundary already defines another shape.

**Interior content padding is retained.** Theme/density-driven text inset, baseline, caret viewport, arrow/step-button spacing and intrinsic affordance spacing remain owned by the affected widget's layout. Zero exterior inset does not mean zero text padding. The change must not force a tiny font, enlarge an intrinsic mark, or enlarge the row to conceal an incorrect layout.

The active editor's geometry may change from today's inset allocation. Its internal content and hit regions must be recomputed from that actual new allocation; retaining stale inset hit geometry is a defect.

### 4.3 One visible edge and meaningful state

The consumer owns cell selection, grid separators and the cell-edge representation of focused/captured/hovered/disabled editor state. The widget remains the source of its actual editing/availability and semantic appearance facts. A cell cursor alone must not be presented as a widget keyboard Capture, and an active popup must not fabricate Capture in its parent.

Every qualified focused/captured editor must have the one appropriate **cell-edge** cue. Removing the child ring while leaving PropertyEditor's current suppression unconditional would produce a blank cue and is forbidden. Leaving both the cell cue and a child ring would produce two cues and is also forbidden.

Cell focus and actual widget Focus/Capture are distinct inputs to one resolved edge presentation. Existing accepted state classifiers and concrete theme/component appearance values remain the source of colors and emphasis. This SPEC proposes no RGB constants or new universal precedence for conflicting states. The implementation disposition must identify the concrete resolution for each adopted family, including disabled/read-only, hover, validation and popup states; an unresolved state combination is an adoption gate, not permission to layer unrelated borders.

Adjacent cells share the existing grid/separator ownership. A shared physical edge must not become two independently composited control strokes or a darker per-row seam. A focused/captured edge replaces or coherently composes the neutral edge through that owner; it is not a second inset or exterior frame. Existing declared paint layers and strict ordering remain authoritative.

Row/cell selection remains discernible while an embedded surface is present. The consumer and widget must compose their existing selection/fill facts so an opaque editor fill does not silently erase required selection feedback. This does not transfer cell selection or value mutation to the editor.

### 4.4 Extents, clipping and pixel alignment

Only current, qualified, finite cell extents may be used. Negative/nonfinite/unqualified extents are refused through the lawful owner path; zero-size or fully unavailable cells do not acquire invented bounds, active hit regions or a fabricated minimum GPU target. No clamp-to-one workaround or arbitrary new minimum column width is introduced.

A narrow positive cell uses the existing font, content layout, clip and affordance rules. Content that does not fit is clipped or withheld by its actual established availability rule; geometry is not guessed from a label and text is not shrunk to force a fit. Any genuinely unsupported positive-size projection is reported as a concrete geometry limitation for review, not hidden by falling back to a nested standalone frame.

HAL-024 traversal remains the owner of absolute placement, scroll and clipping. The mode adds no widget-authored cell clip, extra scroll transform or source-authored absolute coordinate path. Horizontal scroll, pinned-column boundaries and viewport clipping remain unchanged.

Cell allocation, edge snapping, content clipping and input conversion must use the same current scale and geometry snapshot. Snap shared absolute edges consistently at the renderer boundary; do not round each child's width independently into a seam. Logical geometry and physical pixels remain distinct. Native and WASM use this same contract at actual DPR, including fractional scale.

## 5. Ownership and input

| Concern | Sole existing authority retained by the proposal |
| --- | --- |
| Row/column topology and cell rect | Accepted substrate/HTS projection and consumer layout owner. |
| Grid, cell/row selection and exterior cell-edge presentation | Qualified tabular consumer, using current immutable appearance and framework interaction facts. |
| Widget storage, mount lifetime and composite editor child | WidgetTree and existing engine-owned composite transaction. |
| Text, selection, caret, IME, history, semantic edit and constraints | Actual TextField/editor document and its existing editing policy. |
| ComboBox matching, candidate validity and commit | Existing resolver/adapter and normal ComboBox contract. |
| Trigger, arrow, step buttons and internal content hit geometry | Actual mounted widget's layout/input owner. |
| Focus/Capture, reservations and once-only routing | Framework under HAL-328 and the existing qualified session/domain. |
| Popup lifetime, placement and escaping the cell clip | Existing overlay/popup owner. |

The full editor allocation is not a declaration that every point is a caret hit. The actual text viewport, arrow/trigger zone, intrinsic affordance and grid separator hit zones remain distinct. Pointer events continue through the existing routed path once, with the real coordinate conversion. No body-level synthetic event, second key dispatch, guessed Capture, host-created selection or direct peer mutation is admitted.

Expanding an editor into the former exterior gap intentionally expands its surface. Existing consumer arbitration must still distinguish cell selection, editor activation and column-resize handles. The widget may not resize a column, and the consumer may not turn an arrow click into a fabricated caret action. Precise boundary hits are part of acceptance.

### 5.1 Popups

The ComboBox popup anchor is derived from the current full cell shell through the existing popup-placement path. It follows lawful geometry changes, including column resize, scroll, DPR and viewport changes. No stale inset anchor may remain.

The popup can extend beyond the cell only through its existing overlay/clip authority and accepted stacking order. The cell body must not paint the popup outside its own clip or bypass pinned-column/scroll clipping. Popup rows, their own borders and their internal controls are not automatically cell-integrated by this proposal.

Open, close, highlight, commit, cancel, draft preservation and resolver semantics remain unchanged. Existing scroll/virtualization popup cancellation or retention policy is preserved; this SPEC does not select a new one. A popup-visible state must not restore a duplicate standalone shell around the embedded anchor.

## 6. Selected integration mechanism — §13 binding disposition

The selected mechanism is the internal strongly typed `CellEditorPresentation::{Standalone, CellIntegrated}`, selected by a qualified cell mount and consumed by the existing widget presentation owner. It is not a new public customization API. §13 fixes delivery through the existing CMS/factory/closed-composite transaction without changing public `CellEditorFactory` signatures.

The selected mechanism has the following constraints:

1. The consumer selects the mode only for a current qualified cell embedding. The selection travels with existing owner-qualified role/factory/session data, not an environmental global, renderer registry, parent-tree search or ad hoc ancestor downcast.
2. Presentation mode does not become a second stored cell rect. Fresh geometry still comes exclusively through the current accepted cell/layout projection. The host, row/column identity domain and concrete mounted editor must match before a presentation update applies.
3. The existing mount adapter and engine transaction deliver the value before the first paint that claims the integrated surface. Layout consumes readiness and geometry; Paint consumes immutable current presentation. Neither installs a child, synchronizes a document nor publishes canonical state.
4. For a compound host, the existing sealed composite association conveys only the necessary presentation to its actual tree-owned child. ComboBox/SpinBox must not store or directly borrow a TextField widget, duplicate its text paint, invoke an extra child Update or defer a result to a later frame to simulate atomicity.
5. The cell edge and child shell disposition settle coherently. No intermediate frame may have both frames or neither required focus cue. PropertyEditor's current post-exit/pre-unmount interval must remain covered until the actual editor mount/session transition is complete.
6. Current framework state needed for edge presentation must be projected through an owner-qualified immutable preparation path. Paint may not discover live mutable widgets or invent a second focus/capture store. If the existing carrier cannot express the necessary fact, Primary must select a narrow internal extension before implementation; this RFC does not create a generic event or state service.
7. Standalone remains the ordinary default for unqualified embeddings. A lawful change of presentation on a resident qualified cell uses its existing update/dirty path; it is not implemented by replacing the editor or switching widget identity.

Concrete implementation must follow §13's private adapter, current CMS membership and immutable edge preparation. A universal public styling API or extensible user-supplied cell-widget factory is not admitted.

### 6.1 Carrier at the existing mount boundary

One shared **presentation-only embedding value** is selected by the qualified consumer and delivered through the existing CMS/factory/role transaction. Keep geometry on its existing projection and keep mode out of `PropertyValue`/CellSource data semantics. Delivery qualifies the current domain/cell, mount and session; it is not a retained widget reference, executable callback, replacement factory or new host.

The concrete current seams and missing pieces are:

1. **Construction:** retain every existing public `CellEditorFactory` signature and supported custom implementation. A crate-private family adapter at the existing construction/role path applies presentation only to actual supported widget families. Unsupported custom widgets are reported as unsupported; they are not replaced, mutated by guessed type or advertised as integrated.
2. **Resident roles:** ListView's `CompositeChoiceRole`/manifest already carries exact role identity and geometry to phase-qualified work (`cell_mechanics/mod.rs:72–161`). Presentation follows that same publication/sync route. It introduces no second rect or Layout installation. Extend current CMS resident presentation sync narrowly where needed, with equality causing no work; do not add a public generic sync/factory method or remount to apply presentation.
3. **Compound editors:** `src/widgets/composite_edit_host.rs:29–85,103–145,169–205` already holds seed/presentation revision, validated child association, immutable applied snapshots and closed family dispatch. `src/core/composite_text_edit.rs:124–129,630–657` qualifies delegation against the actual relation and framework snapshot. These are the existing owner seams for any necessary presentation propagation; they are not a universal style API. Reuse the real sealed relation and propagate only facts actually required by the child. An already embedded text-only child must not acquire a second shell or text owner. `TextField::set_embedded` (`text_field.rs:3140–3145`) has existing compound-owner meaning; it is not a generic cell-mode setter and must not be repurposed by arbitrary consumers.

No new public enum, trait method or family customization API is admitted. The common capability must not be encoded as three unrelated ListView/PropertyEditor/TreeView styling conventions.

### 6.2 One cell edge requires current owner-qualified state

There are two kinds of existing inputs, neither sufficient alone:

- A consumer already has its own cell/row selection, slots, separators and edit-session/mount identity. These do not prove the editor's actual keyboard Capture, hover, availability or validation.
- `FrameworkAppearanceSnapshot` and `for_owner` (`src/core/appearance.rs:262–273,330–345`) provide immutable framework Focus/Capture facts for an exact owner. `PaintContext::appearance_facts` (`src/core/widget/mod.rs:1032–1043`) exposes the **current painting owner's** facts, not arbitrary child facts. Compound delegation preserves the distinction between host facts and the actual child holding editing authority. Widget semantic/availability/hover appearance still comes from that widget's current published owner result, not guessed framework facts.

The selected owner is the established engine/WidgetTree appearance/current CMS member handoff before consuming Paint. It prepares narrow immutable `CellEdgePresentation` from the consumer's current cell/mount/session and the existing framework appearance snapshot, with widget-owned semantic facts. The consumer resolves/paints the edge and the widget consumes the matching shell disposition. This is not a generic child fact bus or peer lookup from Paint. Keep actual child Capture distinct from host/cell cursor state, include the post-exit/pre-unmount interval, and settle edge and shell in the same lawful frame. Unavailable or stale qualification must not be redirected to another cell or filled by fabricated focus. §13 fixes state precedence and identity requirements.

### 6.3 Readiness is per actual mount and family

The first implementation disposition must enumerate current supported mounts, not label a whole substrate “implemented.” ListView's actual Choice/Bool roles, PropertyEditor's actual shared-factory sessions and TreeView's actual sessions have different readiness and existing cue paths (§3.2). Qualification must cover each affected family and resident refresh route. Non-hosting raw substrate paths remain unchanged until their own hosting authority exists; no topology amendment is needed or proposed to make the presentation contract reusable.

## 7. Identity, lifecycle and retained work

The semantic cell identity remains the existing domain-qualified `(RowId, ColumnId)`, with concrete host/mount/session qualification for delivery. Row ordinal, visible position and a reused numeric ID from another domain are not identity. Mode/state delivery for a retired or replaced mount must be rejected rather than redirected.

HAL-189 residency and interaction pins remain intact. Column resize, reorder, scroll, value changes, geometry changes or mode/state changes do not alone destroy a resident editor. Legitimate bounded offscreen eviction remains governed by HAL-189; active editing, Focus/Capture, IME and popup interaction pins must not be bypassed.

Use the existing closed dirty-flag vocabulary. A real allocation change is geometry work; an edge or shell appearance delta is presentation work; equal inputs cause no new work. Do not add a parallel dirty flag, invalidate unrelated siblings, remount controls, rebuild a Screen or manufacture a new scene to update chrome. A settled unchanged cell must reuse its clean retained fragments under HAL-354.

Entering/leaving editing, cancel/commit, hiding/removing a row/column and changing provider domain retain their exact existing consumer policies and lawful phases. This proposal neither unifies differing consumer blur policies nor resolves unrelated historical wording by reinterpretation. It changes no value, text, history entry or callback. All related child/session updates remain ordered by the existing composite engine transaction.

## 8. Authority reconciliation and explicit amendment gates

This is the **new SPEC required by the closed embedding scopes**. The matrix below preserves the original scope reconciliation; §13 records JC's adoption and the selected narrow presentation exceptions. It does not amend the source of those active documents or supersede unrelated behavior.

| Existing authority | Reconciliation proposed for adoption; exact gate |
| --- | --- |
| HAL-002 / HAL-002A | Preserve one owner, phase separation, explicit state and real input authority. No constitutional exception is proposed. |
| HAL-173 §§3,7,12, Implemented/Closed | Retain cell rect/content projection identity and body-pass clipping. This new SPEC must be explicitly adopted for the new embedding presentation. It must not change `content_rect == cell.rect`, add geometry authority or permit inline cross-cell paint. Popups remain under their separate existing overlay authority. |
| HAL-174 §§2,8,13, Implemented/Closed | Preserve single-cell edit lifecycle and geometry from the cell content projection. Adoption must explicitly admit this presentation/embedding extension without changing lifecycle or commit/cancel semantics. Any actual lifecycle departure needs a separately enumerated amendment. |
| HAL-192 §§2,3,6, Binding ListView closed composite | The closed internal organs and composition remain intact. Current source uses CMS/SharedHts (§3.2), whereas the historical document illustrates direct TabularSubstrate consumption; this draft does not silently rewrite that active document or select a topology migration. The proposed presentation feature must preserve the current qualified closed owner path. A generic injection point, externalized organ, authority wrapper or topology change would require an explicit architectural disposition; none is proposed here. |
| HAL-260A §9.1, §14.3, §16 and §17.5, Binding | Preserve one cell focus indicator and uniform cell-kind dispatch, not hardcoded column paint. Adoption must reconcile the current child-owned cue suppression with consumer-owned integrated edges, including the transition gap. The new narrow widget-presentation extension must be explicitly distinguished from HAL-260A §16's original “consumed only” widget scope. Sealed TabularSubstrate and HTS remain consumed, never modified. |
| HAL-259 / HAL-337 and current SharedHts source | Both inspected document headers say **Draft (Binding upon adoption)**. Their source-correlated engine/handle ownership and geometry-versus-consumer separation are described in §3.2, without promoting either document by this RFC. Preserve the current single geometry/topology owner, frame-ephemeral access and existing lawful mutation paths; add no presentation, widget registry, factory, observers or duplicate topology to the substrate. Any unresolved adoption status is for Primary to verify, not infer from implementation. |
| HAL-201 and HAL-101 §§2.4–2.5 | Add only a reviewed presentation contract; retain ComboBox resolver/commit behavior and the actual WidgetTree-owned TextField child. No host-held editor, copied text or duplicated lifecycle. |
| HAL-189 | Keep identity domains, bounded residency, interaction pins and the closed dirty flags. No new invalidation or remount semantics are adopted implicitly. |
| HAL-024, HAL-328, HAL-354 and accepted paint ordering | Keep one projection/clip owner, real Focus/Capture and once-only input, clean-fragment reuse and strict layer ordering. A new input priority or clip/overlay model is outside this RFC. |

HAL-331 is **Draft** and scoped to PropertyEditor policy. It is not adopted universal cell-embedding authority and is not a dependency that can silently introduce mount strategies or click precedence. HAL-332 is **Rejected / Retired / Inactive / Not Binding**; its historical code citations do not authorize this design. Proposed HAL-363/364 do not supply implementation authority here.

PM-014's four outcomes (real Capture, correct text measurement, qualified pointer geometry and complete exit cleanup) remain required through the current owner. Its historical host-managed mechanism must not be reintroduced: Binding PM-023 requires the real tree-owned editor and ordered engine transaction.

If implementation cannot satisfy the proposal without modifying sealed topology, externalizing ListView organs, changing lifecycle, adding a new keyboard priority or bypassing the composite owner, the exact conflict must return to Primary. Adoption of this presentation contract is not blanket permission for those architectural overrides.

## 9. Binding mechanically testable invariants

| Invariant | Required observable predicate after adoption |
| --- | --- |
| `INV-391-SHARED-CONTRACT` | The same presentation contract is usable by qualified flat and hierarchical cell hosts; each claimed consumer/family has an actual accepted mount and delivery path. Projection-only and plain cells do not acquire widget hosting implicitly. |
| `INV-391-QUALIFIED-MODE` | Every integrated surface traces to an explicit current consumer-qualified embedding and concrete mount; no mode is inferred from ancestry. |
| `INV-391-CELL-RECT` | Valid whole-surface editor allocation equals the current owner-published cell rect; exterior inset is zero on all sides. |
| `INV-391-SINGLE-EDGE` | Grid/separator and state presentation yield one visible cell-edge frame; no nested rounded shell, inner border or duplicate focus ring. |
| `INV-391-STATE-TRUTH` | Current actual Focus/Capture/availability/hover facts produce visible appropriate feedback through one edge; cell cursor is not fabricated Capture. |
| `INV-391-CONTENT-OWNER` | Actual editor owns source text/caret/selection/IME/history and semantic fills; host/cell paints no duplicate text. |
| `INV-391-HIT-GEOMETRY` | Text, arrow/step/intrinsic affordance and separator hit zones derive from the same current allocation used for paint; routed input is delivered once. |
| `INV-391-POPUP` | Existing overlay owns popup escape/stacking and the anchor follows the current full cell surface; no body clip bypass. |
| `INV-391-IDENTITY` | Presentation and geometry changes preserve resident identities and active session pins; stale domain/mount updates cannot apply elsewhere. |
| `INV-391-PHASE` | Qualified presentation and edge ownership settle before paint through existing lawful phases; no Layout installation, paint publication or later-frame repair. |
| `INV-391-RETAINED` | Equal dependencies preserve clean local/composed output; a cell delta does not repaint an unrelated sibling. |
| `INV-391-STANDALONE` | Unqualified/standalone controls retain their original geometry, chrome and behavior. |
| `INV-391-TARGET-PARITY` | Native and WASM use the same mode, owner geometry and interaction contract; font/backend differences are measured separately. |

## 10. Source-owner implementation and test plan

This is a plan for a later authorized implementation, not permission to edit or execute it now. Requalify current files and fixtures before selecting exact test commands. Extend nearest existing tests; do not invent a second widget/paint harness or an additional test framework.

### 10.1 Existing owner surfaces

| Boundary | Existing source/test surface to extend or qualify |
| --- | --- |
| ListView allocation, edge and role publication | `src/widgets/list_view/body.rs` and its inline `tests`; canonical `examples/showcase/tab_list_view.rs`. |
| Role readiness, mounted editor geometry and lifetime | `src/engines/cell_mechanics/mod.rs`, including its existing `try_enter_edit_tests` and `drag_reorder_editor_parking_tests`. |
| PropertyEditor cell frame and lifecycle | `src/widgets/property_editor/body.rs`, its `text_z_order_tests`, `src/tests/property_editor_shared_hts.rs` and `src/tests/property_editor_intent_deferral.rs`. |
| TreeView hosted editor and row/cell cue reconciliation | `src/widgets/tree_view/body.rs`, `tree_view.rs` and their existing routed/session fixtures; qualify actual editor families and preserve row/disclosure behavior. |
| Shared construction, resident refresh and compound propagation | `src/engines/cell_source/mod.rs`, `src/widgets/cell_editor_factory.rs`, current CMS role work and `src/widgets/composite_edit_host.rs` / `src/core/composite_text_edit.rs`; no new general factory or test harness. |
| Immutable editor-to-edge preparation | Existing `FrameworkAppearanceSnapshot`/per-owner facts and accepted mount/session validation; select the precise narrow preparation seam in §6.2 before adding a test for it. |
| ComboBox and actual child behavior | `src/widgets/combo_box.rs`, `src/tests/combo_box_input.rs` and `tests/composite_textfield_public.rs`. |
| Input/numeric shell and family qualification | Existing inline TextField/affected numeric-editor owner tests and existing public composite fixture; identify all shared-painter callers before changing any signature. |
| Scroll/resize/retained paint | `src/tests/interaction_fuzz/list_view_resize.rs` and existing real App/retained fixtures for the affected consumer. |

These locations identify owners, not a claim that each currently contains every required assertion. Family qualification must inspect the actual mounted owner and its retained child/composed output rather than assume all text belongs to the host's local fragment.

The readiness tests must distinguish real ListView roles, PropertyEditor and TreeView sessions, and shared factory families from projection-only TabularSubstrate/legacy List and unrelated grid layouts. Do not introduce widgets into plain/read-only cells to manufacture a second positive consumer. Equal presentation inputs must preserve existing resident identity; source-qualified family updates must reach the current sealed child only where necessary.

### 10.2 Geometry and owner proof

Prove the exact cell rect/child allocation relationship, theme content padding and actual snapped edges at 1x, 2x and a supported fractional scale. Cover a narrow positive cell, zero/unavailable extent, invalid extent refusal and partial horizontal/vertical visibility. No invented one-pixel allocation may stand in for a zero extent.

Verify column resize, pinned and scrollable columns, horizontal/vertical scroll, row reorder, provider-domain change, hide/remove and normal virtualization. Track stable RowId/ColumnId, actual widget/mount and sealed child relation, current role geometry and session. Preserve retained identities on ordinary changes and reject stale/retired deliveries. Include equal-input/no-op and unrelated-sibling Arc/output reuse assertions.

Exercise editor entry, active edit, commit/cancel and post-exit/pre-unmount frames. At each observable frame the correct cell or child presentation owns exactly one required edge; no duplicated or missing cue is repaired later.

### 10.3 Real input and semantic preservation

Use real mounted widgets and the existing routed input/engine transaction as positive proof. Test both existing UI interaction policies where applicable. Direct private writes to selection/Capture or a fake cell editor are not substitutes.

Cover first entry, text/caret hit at both edges, text selection, Unicode content, IME composition, Undo/Redo, read-only/disabled/password policy, focus/capture enter/leave and unavailable cells. Preserve current accepted text/motion contracts and do not add script/length eligibility restrictions for this chrome work.

For ComboBox test arrow versus text hits, actual open/close, navigation, highlight, verbatim commit/cancel, draft preservation and all existing semantic fill states. Test popup placement against the new full shell, including a clipped/scrolled cell and column resize. For SpinBox and intrinsic controls, test their genuine affordance zones and exactly-once value/callback behavior. Cell/row selection and column-resize handles must still work without stealing a child action or double delivery.

### 10.4 Pixel acceptance

Use original GPU output of the actual Showcase List View Choice cells, not HTML/CSS controls, screenshot widgets or a reconstructed scene. Capture full source-bound images and lossless 1:1 edge/content crops at measured DPR. Keep the original 120-unit Choice column, actual theme/density, real text and font provenance.

At minimum cover normal, hover, focused, captured, disabled, selected/unselected cell/row, validation where supported, and popup open/closed states. Inspect grid intersections and each cell edge for gaps, rounded cutouts, doubled strokes, dark seams and wrong overlap; inspect actual text baseline, content padding and arrow/step hit geometry. Pixel expectations must come from the accepted concrete appearance values, not a generic palette color or widened tolerance chosen to hide a mismatch.

Take equivalent standalone control captures to prove no incidental restyling. Include the relevant light/dark and density cases supported by the original controls. Native/WASM visual comparison must record source/artifact identity, theme, density, UI scale, CSS/physical viewport, DPR and font backend. Font-raster differences do not establish a cell-edge geometry difference, and equal compile output does not establish pixel parity.

The existing native Showcase and durable WASM Showcase must first show the genuine ListView Choice result and exercise every other consumer/family claimed by the implementation disposition, including separately qualified PropertyEditor and TreeView paths where admitted. Their exact current hosting/readiness differences must be recorded, not hidden behind ListView-only success. Verify cell input after real resize and scroll. Preserve unrelated browser Device errors as separate RED boundaries; neither old accepted browser pixels nor a new successful build certify the new cell presentation.

### 10.5 Required evidence and limits

The later implementation receipt must distinguish source review, child test exits, real routed semantics, GPU readback and actual native/browser pixels. Preserve all original assertions and failed receipts. A missing browser/IME/popup observation remains explicitly unobserved; no focused test result implies full framework acceptance.

## 11. Prohibitions

- No global theme override, implicit parent discovery, environment flag, hidden per-cell renderer state or general styling service to imitate the mode.
- No mutation of sealed TabularSubstrate/HTS or external widget injection through ListView.
- No host-held TextField, copied text, duplicate child lifecycle, fabricated focus/capture or new input replay path.
- No changing row height, column width, fonts, text semantics, callback/commit order or control policy to make a screenshot fit.
- No independent inset/rounded frame, double focus ring, blank focused editor or body-painted popup escape.
- No guessed rect, stale ordinal identity, remount-on-resize, unrelated subtree invalidation or later-frame synchronization repair.
- No native/WASM fork of the visual contract, CSS-rendered control or claimed pixel acceptance from compilation alone.

## 12. Adoption and completion gates

The source-qualified draft was independently reviewed and JC adopted the framework-wide contract on 2026-11-16. §13 records the selected mechanism. The following review/evidence obligations are retained; adoption is completed, while implementation, semantic/native/WASM proof and JC visual acceptance must not be inferred from it.

Implementation and independent acceptance must demonstrate conformance to these dispositions:

1. **Contract adoption — completed:** JC adopted the Halcyon-wide qualified cell-hosting presentation contract. ListView resident Choice/Bool and PropertyEditor/TreeView session paths are the selected current consumer paths; raw projection-only cells gain no hosting capability. Actual family readiness and implementation evidence must be reported precisely.
2. **Closed-scope reconciliation — selected:** §13 explicitly admits the narrow presentation exception under HAL-173/174, preserves HAL-192's current closed owner path, and replaces HAL-260A's child-cue suppression only where a qualified cell edge replaces it. HAL-259/337 Draft status and all unrelated authority remain unchanged.
3. **Mechanism — selected:** internal CellEditorPresentation, the existing CMS/factory/role transaction with unchanged public factory signatures, private actual-family adapter, closed compound propagation only where necessary, and narrow engine/WidgetTree immutable CellEdgePresentation preparation. No broader fact service or alternative architecture is authorized.
4. **Appearance — selected:** §13 fixes Disabled → actual Captured → actual Focused → actual hover/selection → neutral edge precedence with existing theme sources; validation semantic fills survive and popup-open is not Capture. Conformance still needs source/pixel proof.
5. **Implementation boundary — selected:** existing appearance/WidgetTree preparation, CMS/factory/closed composite, qualified widget shells and the three consumer geometry/edge owners with their nearest tests. A real contradiction returns to Primary; it does not authorize topology, public API, input or lifecycle changes.
6. **Independent acceptance — open until evidenced:** source-bound native GPU and WASM geometry/input/output evidence, standalone and retained preservation, honest physical-browser limits and JC's visual acceptance remain required. A build or adoption entry alone closes none of these gates.

This file is **ADOPTED / ACTIVE / BINDING** for the narrow presentation extension in §13. It authorizes no unrelated topology, editor semantic, input-priority, shader, theme or public API change. Runtime and visual completion require actual evidence under §10.

### 12.1 Coherent implementation objective

One coherent implementation objective delivers the shared presentation path at the **existing qualified cell-host mount boundary**, applies it to admitted actual families/consumers, and proves the original Showcase ListView Choice result first. It must prove reuse through PropertyEditor and qualified TreeView sessions, preserve Standalone and sealed compound ownership, and record per-consumer readiness rather than promise new raw-substrate hosting. Full allocation, widget shell disposition and one cell-edge state settle in one frame; removing ListView padding alone is insufficient. No generic factory, topology change, per-consumer visual fork or separate runtime flag is admitted.

## 13. JC adoption and Primary-selected mechanism — 2026-11-16

This section is the direct JC-authorized normative disposition of the earlier draft alternatives. It is the narrow explicit presentation extension required by HAL-173/174's closed embedding scopes. Cell geometry/projection and edit lifecycle remain unchanged. HAL-192's CURRENT closed ListView/CMS/SharedHts implementation remains closed; no topology migration or external widget injection is authorized. For qualified integrated embeddings only, this section replaces HAL-260A's nested child-chrome/cell-cue suppression with a single consumer-owned exterior cell edge. All unrelated clauses and existing editor semantics survive. HAL-259/337 Draft headers are not promoted.

1. **Mode and delivery.** One crate-private `CellEditorPresentation` has `Standalone` (ordinary default) and `CellIntegrated`. Qualified current ListView Choice/Bool roles and PropertyEditor/TreeView sessions select it through existing CMS/factory/role transactions. Preserve public factory signatures and custom implementations. The private adapter recognizes actual supported families; unsupported returned widgets remain explicitly unsupported. Intrinsic marks retain natural geometry. Numeric factory values remain TextField; SpinBox is admitted only through a genuine qualified existing composite mount.
2. **Allocation and shell.** Whole-surface allocation equals the current full cell rect, including ListView's exact column slot and row height; remove its exterior Choice padding without changing row/column/density/font. Semantic fill is square and edge-to-edge. Suppress only the standalone border, secondary edge, rounded outer frame/shadow/ring, including ComboBox's joined-popup shell. Preserve internal content padding, value baseline, arrow/step hit regions and semantic fills. Existing popup overlay/clip/anchor authority remains; no cell-body escape or new geometry/scroll writer.
3. **Prepared edge evidence.** The established engine/WidgetTree appearance/current CMS-member handoff prepares immutable `CellEdgePresentation` before Paint. Validate the actual interaction domain, `(RowId, ColumnId)`, concrete TreeWidgetId/mount and session where present. Use the existing immutable `FrameworkAppearanceSnapshot`, actual sealed relation/delegation and current widget-owned semantic availability/hover/validation facts. Delegated host Capture is distinguished from actual child Focus/Capture. No generic fact service, peer lookup from Paint, global registry or substrate state is admitted.
4. **One edge precedence.** Disabled/unavailable cannot appear editable; then actual Captured uses `input_chrome(Captured)`, then actual Focused uses `input_chrome(Focused)`, then actual hover/cell selection and existing neutral separators. Existing validation remains visible in semantic fill. Popup-open is not Capture. Use existing theme/component values, physical one-pixel shared-edge snapping and existing paint order; no new RGB constants. Preserve PE's qualified cue through exit-to-unmount and TreeView's row selection while giving only the actual editor cell its edge. Stale/retired/cross-domain/unavailable publications cannot lend an edge elsewhere.
5. **Lifetime and propagation.** Use current CMS roles, mounted identity, session, existing dirty vocabulary and closed composite seed/revision/association. Compound hosts pass only necessary presentation to their actual tree-owned child; no child borrow, duplicated text/Update or new phase. Direct cell TextField has its own presentation role; `set_embedded` keeps its original compound meaning. Equal mode/state produces no unrelated work, replacement or remount. Preserve Focus/Capture, input once-only, IME/history, S8 paste, U1 motion and all standalone behavior.
6. **Acceptance.** Deliver the real ListView Choice pixels, shared PropertyEditor and qualified TreeView use, semantic pointer/keyboard/popup and retained identity at DPR1/2/fractional scale, zero/narrow/clip cases and standalone controls. Require current native GPU readback and focused owner tests, native check, locked/offline WASM Showcase build and matching bindgen. Record source-identical served artifacts without altering the user's browser session or :8787. Physical native/browser evidence is separate; unavailable observations remain UNOBSERVED. Metadata follows existing release policy only for delivered capability. Adoption does not certify implementation, universal hosts or JC's visual acceptance.

## 14. Resident DateTimePicker and full-cell ListView Checkbox — 2026-11-29

**Scoped owner decision.** JC explicitly requests Due date as a real DateTimePicker cell with the same integrated presentation and residency as the existing ListView Choice editor, and the completion cell itself as a compact real Checkbox editor. Narrowly extend the closed family set of §13; preserve HAL-192, HAL-193's prohibition on external factories/children/interception, HAL-188/353 data authority and HAL-189 identity/residency. This is a concrete editor integration, not a generic cell-host platform.

### 14.1 Typed date/time value and presentation

Add `CellValue::DateTime(DateTimeSelection)` using the existing canonical model type in `src/model/date_time.rs`. Retain all existing variants and DataSource signatures. A Ready valid DateTime selection with current visible/readable/editable/committable capabilities admits the real DateTimePicker family automatically, without a ListView-specific external widget factory or separate column registration. A value must pass the existing validate() and picker mode contract. Date, Time, DateTime, DateRange and DateTimeRange use their existing selection types and semantics; mode is immutable for a resident picker. A conflicting mode update is non-ready, never an implicit replacement or conversion. No string parsing, timestamps, null default date, or fabricated selection. Unsupported/non-ready/read-only values have truthful ordinary display and no active editor.

To preserve existing application presentation independently of canonical value, admit only this defaulted DataSource method:
```rust
fn date_time_cell_presentation(&self, row: RowId, column: ColumnId)
    -> Option<DateTimeCellPresentation> { None }
```
`DateTimeCellPresentation` is owned display-only data: `caption: String`, `severity: Severity`, `subdued: bool`, using the existing cell_source Severity roles. The DataAdapter is its sole contract client, with existing capability and revision qualification. It is read alongside the corresponding current typed value before paint, never queried from DateTimePicker/Paint. None retains canonical picker formatting. Caption replaces only the committed-value text, not working/unavailable indications or the popup calendar state. Semantic color uses current theme roles, with secondary presentation for subdued content; the genuine calendar/time affordance remains visible. No interpretation of caption, no display metadata in commit_cell. Preserve typed provider sorting. A read-only display projection into existing CMS Cell/PropertyValue may use canonical formatted text; that projection is not the editable value. Do not add DateTime to unrelated PropertyEditor/TreeView factory admission. All exhaustive CellValue matches must be handled truthfully, preserving prior variant behavior.

### 14.2 Resident editor delivery

Extend the existing private CompositeChoice role/manifest/Phase-2 collection-settlement/layout machinery in place into a closed resident family distinction: Choice carries its unchanged ComboBoxCellEditorSpec and actual CompositeEditorId; DateTime carries the validated DateTimeSelection plus optional prepared presentation and the actual WidgetMountToken of its single mounted editor. The consumer/row/column membership and current manifest/provider revision remain mandatory. Reuse existing desired/mounted/readiness maps, bounded realization, interaction pins, and ordinary WidgetTree mount/removal. No second topology, independent pool scheduler, generic child injection, fake CompositeEditorId or dummy text child. Retain the Choice composite text transaction unchanged. Extend CellEditorFactory only with defaulted date-family construction/sync methods; existing implementations/signatures remain. Construction receives typed value/presentation, exact cell key and typed commit sink, and returns Option<Box<dyn Widget>> (default None). Sync receives the actual qualified widget and the same spec, returns Option<Result<bool, DateTimeSelectionError>> (None unsupported; Ok(changed) distinguishes applied/unchanged). The existing default factory constructs DateTimePicker, syncs only after exact mount/role validation, invokes set_value only on genuine committed-value change, and replaces prepared presentation independently. Equal committed values must not erase the picker's working value, view, scroll or Capture. Provider refusal restores authoritative value through normal synchronization; no false successful commit presentation. No new phase, public generic factory or direct application widget access.

Qualify the actual DateTimePicker via the existing private cell_editor_visual_facts adapter and WidgetTree::qualify_cell_editor. The admitted mount has the full actual current cell rect from the same geometry owner as Choice. CellIntegrated trigger paints square semantic interior, existing text and actual trigger icon, no nested standalone frame/underline or duplicate cell focus edge. Its popup keeps the ordinary complete calendar/time/range content and the corrected window-bound popup/sidecar path, with standalone popup chrome and the existing explicit Apply/Cancel, Capture release, availability and pointer/keyboard semantics. Popup geometry must follow current scrolled/resized anchor, not invent another router or cell-body overlay. The active cell edge remains the existing §13 prepared appearance resolution. Suppress duplicate body paint only for the exact admitted editor projection, and preserve truthful non-ready/read-only display. Scroll/resize/reorder/drag, policy changes, capture, retirement, zero/subset/restored provider order and mode refusal must follow the current ordinary owner lifecycle. Explicit Apply alone submits the typed value through existing DataAdapter::commit_cell; rejected/stale/hidden/retired operations never change the provider. Escape/Capture release retains the existing picker working-value semantics; Cancel is the existing explicit rollback operation.

### 14.3 Full-cell Checkbox in ListView

For actual ListView Bool editor roles only, replace the old natural-size inset child allocation in CMS with the full current cell rectangle (tight width and height, zero exterior inset). Preserve the existing public reconciliation signatures and PropertyEditor/other consumers' existing allocation; the ListView owner selects this concrete internal allocation at its existing shared reconciliation call. The qualified unlabeled Checkbox keeps its intrinsic theme-sized square/check mark, centered inside the allocation, with normal state colors and one integrated cell-edge Focus/Capture cue. The entire allocated cell is its real routed hit surface: down, capture, drag-out/cancel and release use the same actual cell bounds, not cached intrinsic content width or a separately painted hit target. No stretching of the check mark, enlarged hit area outside the cell, fabricated row toggle or duplicate pointer dispatch. Existing standalone/labeled Checkbox behavior is unchanged. A too-small/zero cell follows existing clip/availability rules. Task Planner's completion column is fixed to the current Regular theme's actual checkbox intrinsic width, with no extra horizontal padding; retain shared physical edge composition. If the exact intrinsic-width allocation fails a physical edge test, the only permitted adjustment is the smallest actual required edge allowance, with measured evidence. Preserve empty Bool retirement and other currently working paths.

### 14.4 Product proof

Both Task Planner variants use DateTimeSelection::Date for actual DUE, preserve the existing Today/Tomorrow/Overdue/ordinary date presentation via the prepared caption/semantic facts and current due ordering. Direct picker Apply updates only committed due date and that field of an existing task draft, retaining all other draft fields; recompute visibility, urgency, metrics and provider order through existing model/adapter paths. Cancel/refusal/stale identity never commits. Preserve the actual current Priority Choice editor, form, remaining operations, selection, footer, gear and Escape correction; no unrelated design change. No framework publication or dependency change in this unit.

Tests cover typed roundtrip and mode/validation/refusal, exact full cell layout and real mount, callback once, current row identity and provider order, no paint-time source lookup, repeated equal sync retaining working state, explicit date Apply/Cancel, Escape first releases picker Capture, subsequent ordinary ListView Escape clears row selection as HAL-328 §21, horizontal/vertical clipping and window popup placement, resize/reorder, denied/retired/zero and restored projections, surviving resident identity, unchanged Bool/Choice/standalone controls, actual full-cell Checkbox press and release including former padding and drag-out. Qualify all existing date/time mode variants at their admitted mount/value boundary; the actual product runtime acceptance is Date mode. Native and WASM real Task Planner ready frames, real due cell popup/Apply/Cancel and ordering, compact Checkbox column/full-cell input and exact provider result. Preserve and reuse valid prior proofs. Update affected guides truthfully. No fake or placeholder editor. Completion is the actual working interface, not the amendment.

## 15. Seamless Checkbox surface and configurable non-editing DateTime cells — 2026-11-29

JC's current visual review rejects the remaining separately bordered Checkbox square within the full-cell input allocation. This is a correction of §14.3's visual disposition, not another width adjustment. For the explicitly qualified full-cell ListView Bool embedding, the complete current cell rectangle is the Checkbox's semantic surface: use the existing checked/unchecked, hover, press and disabled fill resolution over that full allocation, no intrinsic square background, four internal border strokes or independent focus ring. Retain the intrinsic theme-sized centered check glyph and existing animation/interaction semantics. The shared cell edge is the only exterior border and focus/capture cue under §13. Preserve current row-selection discernibility and snapped geometry. The existing full-cell hit area, capture/release/drag-out, provider callback and compact intrinsic-width completion column remain unchanged. Deliver the full-surface disposition explicitly through the existing private ListView Bool allocation selector and closed Checkbox family adapter, not by guessing from dimensions or changing every CellIntegrated Checkbox. Ordinary standalone/labeled Checkbox and other consumers' existing intrinsic Checkbox presentation remain unchanged. No extra public API is needed.

JC also requests configurable non-editing date cells: a provider can retain the actual canonical DateTimeSelection while selecting a different display caption/semantic appearance and preventing picker activation. Use the existing HAL-188 Capabilities (editable/committable) as sole operation policy, and the §14 DateTimeCellPresentation (caption, severity, subdued) as display-only input. The latter must also be admitted for current valid visible/readable/unredacted Ready date values when editing is unavailable; do not require editable/committable merely to prepare read-only presentation. Prepare through DataAdapter with the existing revision/capability qualification and bounded realized snapshot. Preserve typed CellValue, order, sort and mutation semantics; no new sentinel, value conversion or paint-time provider lookup. The ordinary read-only date presentation uses the supplied caption and theme semantic/subdued appearance, with no picker trigger icon or interactive editor chrome; None preserves the ordinary canonical formatted date. Existing application custom CellPainter remains the lawful display-only owner when explicitly installed; it consumes the matching prepared application facts, not a live provider. Never display denied/redacted data through this presentation seam.

A change in policy must withdraw the editor's actual input and popup/capture authority in the same normal owner transaction before the read-only presentation appears; suppress obsolete retained paint/hit sidecars, prevent stale commits, preserve the current identity/readiness path, no second input handler or transient fake editor. Re-admission after policy changes uses existing residency and canonical value rules. Maintain the original date working/commit/cancel semantics for enabled cells; no unrelated changes to standalone DateTimePicker or inspector editing. The application publishes the exact affected PolicyInvalidated and cell-presentation invalidation when completion changes even if the typed date is unchanged. Task Planner alone selects noneditable/noncommittable DUE for completed tasks, with a subdued provider caption "Completed" (not a built-in framework label); unfinished tasks retain their current urgency captions and actual picker. Direct date mutation against a completed task is rejected by the actual app provider as well as the UI. Reopening a task restores its editable date presentation and genuine popup, without altering its due date or unrelated draft fields.

This is the final scoped review correction of the current Starter editor unit. Prove full-cell paint as well as full-cell input: no inset box or double border in actual checked/unchecked/hover/pressed/selected pixels; natural mark not enlarged; unchanged standalone/other consumer visual behavior. Real app proof: completed date displays its configured alternative and cannot open with pointer or keyboard, unfinished date opens/commits normally, complete an open-date row while the picker is active via a qualified provider policy change, observe no stale popup/input/commit, reopen the task and verify its original date and actual editor. Preserve previous valid receipts and the current isolated local-source candidate/distribution boundary. No new release action, unrelated new widget or Website scope expansion.

## 16. Task Planner completion-column proportion — 2026-11-29

JC's current visual review supersedes ONLY the Starter-specific intrinsic-width sizing requirement in §14.3 and §15. Use a fixed 24 logical px DONE column for the current 24 logical px row (square full-cell surface), with the unchanged Regular 16 logical px natural Checkbox mark centered inside. No extra exterior inset, inner square, enlarged mark or change to framework Checkbox default geometry. Preserve the actual full-cell semantic surface, shared physical cell edge, selection/capture, ordinary drag-out and provider semantics. This is a Primary-selected visual proportion in response to JC's latest request; qualify the actual ready application in both themes. No other consumer's sizing changes.

## 17. Exact full-cell physical seams and accent review — 2026-11-29

JC's actual screenshots identify narrow unwanted strips and irregular seams around the DONE column and adjacent regions. The latest 24x24 full-cell proportion and natural check remain required. Audit the actual current completed layout slot, snapped header/body boundaries, existing shared cell-edge segments and ordinary grid separators, clip/scroll/pinned-domain transforms, actual splitter and viewport/footer junction. Establish from actual captured pixels which strips are the lawful splitter/edge and which are duplicate or displaced; do not erase legitimate splitter, scrollbar, or resize affordances. Fix the exact existing edge/geometry owner, not Checkbox-specific compensating offsets or a painted mask. Each shared physical grid segment has one authoritative stroke; neighboring ordinary separators and qualified integrated cell edges resolve a common snapped boundary and do not leave a second parallel strip, crack, overlap, or inconsistent endpoint/intersection. Preserve §13 precedence, all existing non-Bool editors and standalone controls, row selection, clipping, and actual capture/hit geometry. Test actual native 1x/2x and fractional-scale seam geometry, current narrow completion column, scrolling, resize/pinned cases and adjacent selection/focus/hover, and actual current TODO pixels. No speculative broad renderer change or claim that the screenshot alone identifies root cause.

For the initial TODO color review, use the existing application Theme construction/replacement owner, not global Halcyon default palette mutation or a hardcoded Checkbox color. Retain neutral content surfaces and the existing row-presentation strength policy; replace TODO's accent palette with a richer blue family. Light: accents.primary #2563B8, hover #1D51A2, muted #427BBF, background #DCE9FA, borders.focus #2563B8. Dark: primary #356DB7, hover #417AC5, muted #6796D2, background #24364D, borders.focus #79ACF1. Both templates use the same explicit theme recipe on initial construction and theme replacement. Existing checked Checkbox and other lawful accent consumers use these actual Theme values, white natural check mark remains legible. Completion is not a new framework Bool semantic role. Preserve other global Theme constructor values and product consumers. This is Primary's selected visual-review candidate; actual visual acceptance by JC remains open.

### 17.1 Single header/body boundary stroke — 2026-11-29

The mounted native Metal diagnostic establishes two distinct strokes at the same logical header/body boundary: header chrome owns its bottom stroke inside the header clip, while the first integrated body cell independently owns its top stroke inside the body clip. At DPR2 the actual first cell is (83,24,24,24); physical x180 samples header stroke y47 RGB150, duplicate body stroke y48 RGB213, and cell fill y49 RGB253. The SplitPane divider/handle x162–165 and body left edge x166 are distinct legitimate owners, not this defect.

**Selected single owner.** Keep ListView's existing fixed header-chrome painter as sole emission owner of the entire common horizontal header/body boundary, including qualified editor top-edge segments that meet it. Keep the existing header-side placement: let B be the current common boundary snapped in the actual composed physical-pixel basis; the resolved stroke occupies [B-width,B), within the existing header clip. Do not move the header, body, viewport, or editor allocation. Do not paint an additional body-side stroke. For uncovered intervals and qualified Idle editor segments retain the existing one-physical-pixel strong header separator. For a qualified non-idle segment resolve the exact existing §13 state/priority and input_chrome color/width (Focused/Captured retain their existing physically snapped cue thickness); the resulting segment REPLACES the baseline header stroke there, not overlays it. Preserve the ordinary strong separator outside those intervals. Partition disjoint horizontal spans at the same snapped endpoints, with deterministic existing priority at any coincident segment or intersection. No double baseline, gap, adjacent compensating line or second edge owner.

**Closed handoff.** Extend only the existing prepared CellEdgePresentation/WidgetTree cell-edge preparation for the actual ListView -> its own ScrollArea/body -> its actual qualified CMS editor relation. Use the actual current closed ListView/body association and both concrete live mount identities, same root/window/interaction domain, current completed layout/viewport and current scroll/pinned/clip projection; qualify the header recipient only for this boundary. The existing body allocation/edge resolver supplies the current real edge segment and its state (including the existing selected/hover precedence) once. Reuse that resolved segment result and completed geometry in one immutable per-ListView boundary projection prepared at the existing pre-Paint cell-edge boundary, not a second derivation from row index, header column labels, guessed row height, provider reads or widget-type-name inference. Keep the actual body consumer the authority for its editor membership and cell state. Header receives only the admitted boundary span, resolved state and exact identity/lifetime evidence, never body widget internals or an independent Focus/Capture fact. This is a closed projection handoff, not a new generic appearance/geometry registry or public API. Use existing scoped owner/mount declarations and bounded realized members; no arena scan or extra layout/Update/phase.

Transfer a horizontal cell-edge segment only when the exact current top edge of a live visible body cell meets B in the common snapped composition basis, the header is present, and the segment overlaps the actual visible header/body common interval after the same current column-domain and viewport clipping. Apply each scroll transform exactly once; a pinned slot must stay pinned. The body shared-edge painter excludes exactly that admitted interval of its coincident edge, using the SAME prepared disposition; the header emits that interval once. With fractional scrolling, clipped partial rows, hidden header, hidden/stale/retired editor or no actual coincidence, do not synthesize a top cue at the viewport boundary, and do not suppress any still-visible ordinary body edge. No change to other horizontal/vertical edges, ListView selection, resize, column ghost, footer, standalone controls or PE/TreeView owners beyond existing physical segment law. If real evidence establishes another defective segment, correct its actual existing owner under §17 rather than hiding it.

**Retained dependency.** Both existing fragments consume the same immutable partition and eligibility evidence; compare against the previous completed projection before retained reuse and dirty only the header owner and body composition/paint consumers whose emitted segments actually change, plus necessary ancestors. Changed membership, scroll, clip, column placement, DPR, header visibility, and editor/selection/hover/focus/capture state cannot leave one half from a previous projection. Equal projection stays clean. Header paint must not query peer state; body paint must not publish facts to the later header. No geometry mutation in Paint, AllowPaintMutationGuard, clip relaxation, extra overlay or Z-range workaround.

**Focused proof.** Extend the existing mounted SplitPane/ListView Metal diagnostic into a real post-correction witness. At DPR1/2/1.5, initial and actually scrolled including exact row-aligned and partial-row offsets, pinned/unpinned, inspect actual composed scene and GPU pixels: one common stroke only (at the above DPR2 coordinate the ordinary idle case preserves y47 and removes the body duplicate at y48), correct strong ordinary intervals, actual Focus/Capture top segment replacing baseline with existing cue color/thickness, no false cue on noncoincident rows, unchanged actual 24x24 cell/hit geometry and legitimate splitter. Verify focus/capture/availability changes with clean retained geometry, hidden/restored header, retirement, viewport resize, and unchanged unrelated fragment reuse. Preserve valid previous witnesses. This resolves only the demonstrated owner gap; no additional broad refactor or product acceptance is implied.

## 17.2 Leading exterior cell edge — second visual review, 2026-11-29

JC rejects the persistent double vertical appearance along the left edge of TODO's completion column. The new actual screenshot at DPR2 (694x1322 cropped pixels) shows the established SplitPane separator at x404–405 RGB150, the existing handle gutter at x406–407 RGB247, and the integrated idle cell's exterior left edge at x408 RGB213, followed by cell fill. These are distinct paint owners; the unwanted second line is the neutral exterior cell stroke, not an additional Checkbox border or a duplicate SplitPane. Keep JC's previously required visible SplitPane dividers (Always), all their metrics, actual input, resize and focus behavior, and the already corrected header/body seam.

Select a narrow explicit construction-time ListView presentation policy `with_leading_cell_edge_at_rest(visible: bool)`, default true to preserve all existing consumers. TODO's actual task ListView in both templates selects false. This means only the idle, neutral left-facing exterior shared-cell stroke on the actual leading visible boundary of the ListView body is omitted. This is a legitimate open-edge grid presentation, not a SplitPane-dependent mask or inference of adjacency. The existing prepared ListView cell-edge projection must qualify the actual current visible leading interval using current body viewport/column-domain clip, current completed cell rect and canonical physical transform, same live consumer/member/window/domain. Only the actual coincident left exterior edge with no visible preceding cell interval qualifies; do not remove a real interior shared edge, any right/top/bottom edge, a clipped partial-cell edge or any non-Idle state. The existing resolved Focus/Capture/selected/hover/disabled stroke precedence remains fully visible. No extra blank margin, moved allocation, global clip adjustment, new owner lookup or separate Checkbox/SplitPane painter. Compare the current admitted disposition in the existing retained handoff; no additional preparation phase or generic appearance service. Prove the default and opt-in variants, actual TODO idle single separator, selection/hover/Focus/Capture and scrolling, pinned/unpinned, resize, column order, DPR1/2/fractional, no change to the previous §17.1 witness or other consumers.

## 18. Full-cell Bool color refinement — second visual review, 2026-11-29

JC rejects the previous overly saturated full-cell blue plus white checkmark and aggressive readout fills. Supersede only the color candidate at the end of §17 and the fill/mark colors in §15 for the already qualified full-surface ListView Bool presentation. The square full-cell allocation and natural mark, semantics, disabled fill/mark, ordinary unchecked/hover/press animation, shared edges and other Checkbox variants remain unchanged. For enabled full-surface Bool, checked resting fill uses the actual theme accents.background; checked hover interpolates toward accents.hover by 0.10 times the existing hover_t, and the existing check_t interpolation from the unchecked surface remains authoritative. The natural mark uses the theme accent primary, adjusted only as necessary toward a contrasting neutral endpoint to achieve at least 4.5:1 against the resolved checked fill at rest and hover, then the existing check_t alpha; no hardcoded white mark for this mode, no new color state or completion semantic role. Preserve the existing standalone and other integrated Checkbox colors. The existing theme-relative semantic palette provides a restrained colored surface with a legible colored mark; do not invent a second widget or inner fill.

Primary's next explicit TODO application theme candidate (both initial and replacement, both templates): Light accents.primary #4A6F98, hover #3B6089, muted #7295B8, background #DFE8F3, borders.focus #4A6F98; Dark primary #527BA6, hover #618CB7, muted #7B9CBC, background #2B3F53, borders.focus #87ACD0. Preserve global Halcyon Theme constructor values and all other app theme fields. No product approval is inferred from this candidate. Qualify actual mounted Light/Dark pixels, checked/unchecked, state transition, disabled, geometry and exact input once-only, color contrast, unrelated fragment retention. No rebuild/requalification of unrelated work.

### 18.1 Checked hover contrast and actual defect qualification — 2026-11-29

JC reports that hovering the completed "Clean workspace" row produces a very pale Checkbox with its checkmark still white. The uploaded 164x154 crop contains checked interior RGB(54,99,183) for the neighboring row, RGB(227,234,244) for the reported hovered row, and white marks. This establishes an actual visual failure, not its root cause or the exact executable identity. Do not assume the pending §18 palette revision has already fixed it. Reproduce the actual routed hover over the completed task's text/row and separately directly over its real resident Bool editor, hover leave/reentry, selected/unselected, disabled and actual press/release transitions. Independently trace canonical checked state, check_t/hover_t/press_t and their actual animation samples, current qualified theme colors, prepared row and cell appearance, actual retained fragment, clip and composed layer order; distinguish the editor's own resolved color from row overlay/retained composition or invalidation defects. Correct any established underlying owner violation in its lawful existing mechanism, not via a cosmetic mask, changing completion or selection semantics, suppressing hover, or a new parallel state. Preserve the current §17.1/17.2 geometry and all prior behavior.

In the admitted §18 enabled full-cell Bool mode the actual resolved checked surface and mark must remain coherently contrasted (at least 4.5:1 for the fully checked glyph against the actual composed checked fill across resting, hover, selected and physical press/release states). The same existing widget owns semantic fill/mark resolution; account for its actual current press overlay and composition when determining contrast, without duplicating animation or input state. Existing check/uncheck transition retains intentional alpha animation; do not use that as justification for unreadable steady checked states or hover-induced false unchecked appearance. Ordinary standalone/other Checkbox variants remain unchanged unless an independently reproduced underlying shared defect requires the narrow correction. Prove current mounted TODO behavior with actual pixels and correct input and mount identity in Light/Dark; no acceptance claim from palette adjustment alone.

## 19. Consistent ListView row hover across neutral integrated faces — 2026-11-29

JC observes discontinuous row hover in TODO: static Task and read-only Completed Due show the row band while ordinary resident Priority/Date faces obscure it. Preserve the existing ListView row-hover authority and HAL-188 precedence (selected row takes precedence over hover); do not change row selection semantics or replace row hover with cell-only hover. For the existing actual qualified ListView CellIntegrated Choice and DateTime trigger surfaces only, when their row is hovered and not selected and the actual widget resolves an enabled ordinary neutral resting input fill, resolve that fill to the exact existing list.row_hover color instead of the idle neutral input surface. Thus the same row band continues across static Task, read-only Due and ordinary live Choice/Date cells. Preserve actual local hover/edge state; a row hover does not manufacture editor hover, Focus, Capture or popup state. Disabled/unavailable, captured/focused, popup-open/revealing, non-default semantic/validation/browsing/custom/loading fills and all Bool semantic faces retain their existing owner resolution and priority. A selected row continues its existing selection presentation (no new hover override). Unhovered rows retain existing fills. Preserve the existing §18.1 full-surface Bool exclusion and actual contrast proof, completed date read-only semantics, edges and all input/geometry contracts.

Deliver the existing row owner fact (hovered row and selection precedence) through the already prepared closed ListView/CMS current-member projection before Paint, qualifying current RowId/ColumnId, editor mount, consumer mount, window/domain, and family. Reuse existing hovered/selected allocation facts where semantically identical; otherwise narrowly distinguish row fact from cell hover, not a new parallel hover authority. Widget's actual paint owner resolves its own ordinary neutral face with that prepared input. No paint-time peer/widget/provider lookup, mutation, overlay over editor glyphs, Z adjustment, new public style registry, global state, additional phase or broad arena scan. Dirty only affected retained editor/body fragments when qualified resolved fact changes/retirement occurs; no remount or layout. Keep non-ListView embeddings and standalone controls unchanged. Prove actual native composed pixels in completed/unfinished rows on pointer enter/move across Task/Choice/Date/Bool/leave, selected vs unselected, actual active/disabled/semantic editor states, both themes, retained old/new row invalidation and no change to value/selection/capture; preserve §17 seams and §18.1 Bool strict contrast. This is Primary's selected technical disposition of the observed visual inconsistency, not a new application action or generic row-selection policy.

## 20. Read-only DateTime presentation continuity — 2026-11-29

JC's latest TODO screenshot exposes different horizontal inset, baseline and grid treatment between the static Completed caption and resident DateTime triggers in the same column. Preserve §15's non-editable typed value, read-only subdued caption, base row tint/selection and absence of calendar affordance and interactive editor chrome. For admitted prepared read-only DateTime captions, match the actual integrated DateTime trigger's text geometry: existing theme text_field.padding_x leading inset, same font size/weight and canonical HAL-092 §8A text placement using the same theme baseline correction. No content-dependent line-height centering; no phantom calendar-width reservation in the read-only cell. Keep explicit custom painter authority; TODO's actual DUE custom painter must use the same existing public text placement helper and theme metrics for this case, without altering Task or unrelated custom columns. The built-in date presentation path follows the same contract.

The read-only DateTime cell belongs to the same neutral shared grid as its editable neighbor: include its actual realized qualified cell allocation as a display-only neutral segment contributor to the existing ListView consumer-owned physical edge resolver, with current prepared readable/unredacted typed date presentation and non-editable operation policy, no manufactured editor mount or appearance facts. Merge coincident boundaries once with the existing live editor contributions, preserving higher priority actual active edges, header/body and leading-edge dispositions, clipping, separator ownership and existing genuine cursor/selection cues. Use existing subtle idle grid strokes, not a separately painted input border, covering fill, new interaction state or fake control. Row tint and subdued text remain visible. Keep other static cells and standalone controls unchanged; denied/redacted or stale data do not qualify. Reuse the current bounded preparation and owner invalidation path, no extra phase, peer paint read, layout shift or generic registry. Verify adjacent completed/open cells, consecutive completed cells, complete/reopen transition, selected/hovered rows, both themes, ordinary native GPU pixels and exact shared baseline/inset, absence of double edges and continued non-editability. Targeted preservation only. No new application behavior or scope expansion.

## 21. Abutting TODO split seams — corrected disposition, 2026-11-30

JC's requirement is **no visible parent-background gap between adjacent
panels**, not merely a thinner divider. The qualified one-unit compact
result still has at the aligned TreeView/ListView header seam Light RGB
223,223,223 / 247,247,247 / 223,223,223, and Dark RGB
40,42,48 / 32,32,32 / 40,42,48. At 2x the intervening strip occupies two
physical pixels. The latest marked screenshots identify that same
discontinuity at the left header junction and the unwanted interruption
at the right ListView/inspector junction. This is a remaining defect, not
an accepted gutter aesthetic.

Both actual TODO splits use the corrected zero-allocation compact option
of HAL-267 section 17. Both select existing OnInteraction: no independent
resting splitter line, reveal the actual affordance on hover, drag or
existing genuine focus. The ordinary ListView exterior border and
legitimate panel edges remain controlling; do not add a duplicate
resting line or paint a compensating strip. This supersedes the prior
one-unit compact and inner Always selection. The application does not
select changed defaults for any other SplitPane consumer.

Acceptance is the actual assembled native and installed browser TODO:
the two panel rectangles meet at exactly one boundary; every physical
pixel at the idle aligned header seam belongs to the adjoining header
surfaces and their genuine shared edge, with no intervening parent
background. The right seam must likewise have no allocated blank strip
or duplicate divider line. Cover actual header and body, light/dark,
coherent 1x/2x, fractional edge placement where relevant, and ordinary
hover/drag/leave. Preserve real resizing, retained identities, all
existing cell/header/row edge ownership, completed field availability,
draft actions and text placement. Do not substitute a measurement of a
smaller blank gutter for this visible acceptance criterion.

### 21.1 Genuine list boundaries and aligned inspector header (2026-11-30)

The maintainer's next visual review preserves the zero-gap compact SplitPane and its OnInteraction affordance. Restore the genuine task ListView exterior vertical edges independently of SplitPane: the former TODO-only selection of `with_leading_cell_edge_at_rest(false)` in section 17 is withdrawn. Both sides of the displayed ListView must read as continuous, thin, neutral structural boundaries, including its header/body/footer junctions and visible empty body space. Resolve one physical stroke per side on the actual viewport boundary. A coincident integrated cell edge, selected row cursor, or live editor focus/capture cue retains its existing state priority and replaces the coincident neutral segment; never double the stroke, hide a valid cue, or substitute a blank gutter. Preserve the actual splitter's zero allocation and interaction geometry. Use the existing ListView header and prepared body/edge owners; where the current ordinary exterior-edge capability is insufficient, extend that same closed presentation with an explicit per-instance construction choice, enabled in TODO and preserving existing behavior elsewhere. No cross-pane paint authority or independently allocated splitter decoration.

At rest, the ordinary unpinned TreeView and ListView headers, including every TODO column, use the same theme header background. Preserve legitimate transient sort/hover/press/resize feedback and existing pinned presentation; correct stale or unintended shading in its actual owner, not by suppressing interaction or changing global theme colors. The maintainer has withdrawn the previously selected aligned Inspector header band. Compose the inspector with the existing GroupBox instead, captioned "Inspector", using the compact existing input-group recipe and the existing SectionHeader/Divider presentation for the Notes subsection as demonstrated in the Showcase Overlays and Windows section composition. Remove the former example-local InspectorHeader completely. The finite existing inspector scroll viewport contains the intrinsic-height GroupBox and its form, with compact separation from the genuine ListView side edge, no doubled outer padding, and no second Inspector title. Preserve the existing field order, completed-field availability, actions immediately after Notes, narrow field wrapping, horizontal and vertical reachability, and selection/draft ownership. GroupBox and SectionHeader semantics remain unchanged; no new widget, custom-painted chrome or framework behavior follows.

Acceptance is the real assembled TODO on native and the ordinary Website route: clean aligned idle TreeView/ListView header band, ordinary compact Inspector GroupBox, genuine continuous task-list side edges without extra gutters or duplicate cell borders, complete-looking existing integrated Checkbox cells, and unchanged valid interaction cues. Correct source first, build and inspect the actual changed visual result. Reuse existing evidence; no new tests merely for visual styling and no broad replay.

## 22. Completed TODO task Priority availability (2026-12-01)

**Binding, scoped application correction.** Completed tasks must not accept direct table Priority edits. TODO uses its existing committed completion fact to publish Priority and Due as readable but noneditable/noncommittable when completed; the completion Checkbox remains actionable. Keep the actual priority value, sorting and existing committed-versus-draft semantics. Inspector availability continues to follow the effective displayed draft under its existing contract: a pending inspector reopen does not reopen the committed table task until Apply. Reject direct Priority mutation for a currently completed committed task in the model, including stale provider callbacks, without changing its value, revisions or unrelated draft fields. Preserve the existing admitted priority edit path for open tasks.

Publish the exact Priority and Due policy/presentation invalidations on completion transitions, including retained identities leaving and reentering the filtered projection. Use the existing HAL-188 capability and HAL-391 resident Choice admission/retirement path. The completed Priority cell retains its actual readable value as a subdued ordinary read-only caption, using the existing integrated Choice text inset, baseline and theme metrics, without an active popup affordance or manufactured editor. TODO's installed custom CellPainter owns this display-only projection when the actual resident editor is absent. Preserve existing row/grid/selection composition and ordinary open-task Choice presentation. Reopen restores the genuine Choice editor for the unchanged priority value. No new public API, separate policy owner, direct application child access, duplicated input path or framework-wide disabled-row policy is admitted.

Verify initial completed and open rows, actual completion/reopen by existing controls and command settlement, withdrawal of a live Priority popup and its input/commit authority when the task becomes completed, stale commit refusal, restored genuine Choice operation, filtering/sorting/scroll, preserved task identity/drafts and the existing inspector completion policy. Adapt only assertions directly superseded by this requirement. Qualify actual routed input and representative native output, plus ordinary WASM source compilation; reuse unchanged owner evidence. No unrelated appearance, tour or Website change.

## 23. Intrinsic Light cell-editor material continuation (2026-12-01)

**Status: Adopted / Binding, scoped HAL-404 appearance correction.**
The maintainer requires PropertyEditor and its structural peers to
participate in the refined Light material family. The intrinsic
Checkbox indication in a qualified integrated embedding other than
the explicitly admitted full-surface ListView Bool presentation
may now use the ordinary stock Light mechanical Checkbox recipe,
without a separate external shadow or independent focus cue.
The intrinsic indicator is not an exterior frame for the cell.
The already prepared current cell edge remains the only exterior
cell boundary and focus/capture authority.

Qualified integrated ComboBox and SpinBox may use the ordinary
Light neutral internal-affordance gradient within their existing
actual internal rectangles at enabled neutral rest. HAL-012's
dated dense-data refinement specifies the appearance and semantic
admission; preserve every actual non-neutral state and explicit
override. Whole-surface allocation, semantic square fill, existing
shared seams, text/child geometry, capture and popup custody,
availability and all value transactions remain unchanged. No
new editor family, mount, mode, factory or public API.

The independently enclosed DateTimePicker popup from an integrated
cell participates in the new popup appearance, with its current
anchor, outer boundary, overlay lifetime and input authority.
The trigger remains integrated and does not regain a standalone
frame. This does not change HAL-391 sections 13–22's current
prepared-edge, full-cell Bool, TODO completion/availability and
abutting-pane requirements; the common stock Light header
material is the new shared rest background under section 21.1.
Explicit product palettes and Dark remain authoritative.

## Stock Dark intrinsic cell-editor continuation (2026-12-01)

**Status: Adopted / Binding.** Section 23's precisely scoped natural
intrinsic Checkbox, neutral internal ComboBox/SpinBox affordance,
shared data-header and separately enclosed DateTimePicker popup
appearance extends to stock Dark under HAL-012. Keep the actual
cell-owned exterior and focus/capture boundary, square semantic
fill, live editor and transaction owner, all special/explicit states
and the existing full-surface Bool/Task Planner contrast and behavior
laws. No new frame, shadow, mount, editor mode, factory or API.

## 24. PropertyEditor neutral cell-boundary continuity (2026-12-12)

**Status: Binding scoped correction.** JC identified discontinuous column separators and spurious horizontal boxes at resident editor cells in PropertyEditor. HAL-260A §14.3 remains the authority for the ordinary PropertyEditor grid, its data-row and band topology, and its actual column-hover/resize cues. HAL-391 §§4.2–4.4, 9 and 13 continue to govern qualified editor embedding, state truth and one resolved shared edge. For this consumer, §13.4's one-physical-pixel neutral shared-edge wording and the exterior-frame wording do not introduce a new neutral grid or require a four-sided idle frame where the ordinary consumer has no such frame.

A qualified integrated PropertyEditor cell at neutral rest MUST preserve exactly the ordinary grid's existing separator intervals, theme color, snapped boundary placement, and logical thickness (the existing one-logical-pixel ordinary column separator). The ordinary data-row topology has no horizontal neutral cell divider; therefore no neutral top/bottom segment or additional exterior stroke may be introduced merely because a real editor is resident, including Checkbox. Adjacent resident and ordinary cells at the same column boundary must have identical neutral coverage, with one emission at the existing separator position, including at fractional DPR. Band rows retain their ordinary uninterrupted appearance. Where physical snapping is necessary it must be derived once from the same existing PropertyEditor geometry for both ordinary and integrated intervals; no independent offset or width calculation from editor type or child geometry.

For actual non-neutral editor/cell state, retain the existing HAL-391 §13.4 state truth and emphasis, resolving the genuine Focus/Capture/hover/selection cue once against the consumer's ordinary boundary; a genuine non-neutral cell-edge cue may span the other sides, but residency alone never supplies one. Preserve disabled/unavailable truth, selection/fill, validation, exit-to-unmount and no fabricated capture. For coincident vertical segments, the actual active column-resize cue owns the actively resized separator; actual Captured/Focused cell cues take precedence over a merely hovered column separator, which in turn takes precedence over ordinary hover/selection and neutral segments. Preserve noncoincident cell cues and ordinary active/hover separator geometry and theme values. Resolve each common interval once, not as overlapping or displaced parallel strokes; no extra horizontal neutral marks, mask, nested child frame or Checkbox compensating offset.

Use the existing explicit consumer-qualified prepared edge handoff and existing consumer geometry/paint ownership. Keep actual mounted identity, availability, retained invalidation, clip/scroll and hit semantics. No new presentation mode, generic registry, global style change, widget-type inference, public API, geometry/topology/mount changes or new rendering phase. ListView's existing physical-pixel grid and qualified header/body/exterior handoffs, TreeView, and standalone controls remain unchanged.

## 25. Stock Dark integrated cells (2026-12-29)

**Status: Adopted / Binding.** Use the HAL-012 desktop roles within the
existing integrated ownership. The integrated standalone-frame suppression
and §24 PropertyEditor seam intervals remain exact. Apply ordinary row
lines only where the consumer has a row line. A visible editable face may
use the field surface at rest. The actual editing owner uses the stock edit
face and an eligible two-pixel inset focus cue. Preserve the cell-owned
boundary, current edit affordances, active endpoint, committed value and
explicit state cues. No second editor box. Use a pending bar only for a
real authored pending fact. Loading, stale, focused or merely selected
data is not a pending user modification. An application can present its
own domain alarm or pending state through existing supported presentation
paths. No guessed diagnostics, new data-source fields or erosion of Bool,
choice, DateTime, capture or read-only behavior.

## Stock Light desktop presentation (2026-12-29)

**Status: Adopted / Binding under HAL-012 INV-012-DESKTOP-PARITY.**
Apply the same integrated boundaries, body and editor state rules from
§25 in Light. Keep the independent consumer-specific seam contract.

## 25. Resident Boolean controls in TreeView cells (2026-12-30)

**Status: Binding scoped extension.** An editable Boolean in a non-tree data column of a TreeView is an interactive cell. This section admits that specific embedding under §2.1. The existing TreeView session path continues to own all its current editor families. ListView and PropertyEditor retain their existing contracts.

### 25.1 Mount and lifetime

TreeViewBody supplies the currently realized visible rows, resolved body slots and authoritative viewport-relative cell allocation. For a current editable `CellSource` value of `PropertyValue::Bool` outside the tree column, use the existing CMS resident Boolean pool and ordinary factory Checkbox. A Boolean is never an on-demand edit session. Disclosure, tree-column labeling, tracing, read-only projections, missing cells and non-Boolean cells keep their existing owners. No editor may be mounted over a disclosure, separator or another editor.

Use the current source identity, stable node and column identity and live mount. Reconcile the current projection in Layout from realized values. Preserve each surviving resident across scrolling while visible, reordering, value refresh, palette and geometry changes under HAL-189. Retire a dead binding, including source replacement, a confirmed empty projection, removed nodes and loss of the editable Boolean role. A numeric key reused in a new source cannot inherit a pending write. An unresolved allocation cannot qualify a new target. A value change must not require topology replacement. A refresh that changes mount eligibility or effective editor state must reach the corresponding reconciliation before relying on the new presentation.

Use the existing HTS geometry and PM-017 viewport arithmetic, including fractional scroll. The cell, its hit target, its child clip and the prepared edge must agree. Keep the intrinsic checkbox mark within the available slot and preserve the cell cue under §13.4. No overflow or target survives a collapsed allocation. Include current real mounts in the existing child clip without displacing another column, session, disclosure or guide. Paint consumes the prepared cell facts once and performs no source query, mutation or mounting.

### 25.2 Input and writes

The resident Checkbox owns activation under HAL-111 and HAL-397. A press on the control is already excluded from row activation by HAL-371 §4. It must not also select or open a leaf, toggle a branch, enter an edit session or start a range gesture. Ordinary input outside the control retains its existing ownership. Disabled controls cannot fall through to activate a leaf. Preserve ordinary keyboard, focus, cancellation and pointer routing.

Gate interaction by current source, membership, editable Boolean value, availability and an explicit `PermissionAction::Edit` permit for the current body-slot ordinal. At delivery revalidate the original binding and proposed value against the authoritative current cell. Submit one qualified change through `CellSource::validate` and, on success, at most one `commit_cell` at that address. Never resolve a deferred proposal by visible row number, current selection or a replacement source. Source rejection, stale delivery and unchanged values publish no successful change. Synchronize the actual checked and enabled states from the authoritative source after settlement, including refusal. Synchronization emits no toggle. Use the existing owner invalidation path. No second write owner, input interceptor, application overlay or periodic rebuild is admitted.

### 25.3 Acceptance

Exercise ordinary routed input on the real mounted control and independently on the adjacent leaf and disclosure. Verify a single write, rejection and resynchronization, permission and disabled behavior, visibility and identity changes, source replacement, empty and narrow slots, scrolling, retained theme changes, and unchanged activation, tracing and editor cues. The native and browser example must demonstrate an interactive check and independent leaf activation.

## 26. Resident text entry over provider-owned drafts (2026-12-30)

**Status.** Binding scoped extension of §§13 and 14 for ListView. An application can offer single-line text input in a real table cell and keep the exact display string through virtualization. Examples include a pending decimal, a short label or a quantity. The table owns realization. The application owns the meaning of the text, raw drafts, validation and publication of accepted data.

### 26.1 Opt-in and eligibility

Add a typed, default-off provider offer under HAL-188. An eligible cell uses one ordinary tree-mounted TextField. Do not equate every editable number or string with a new offer. A readable, visible, unredacted, editable and committable Ready String, Int or Float is required. Existing configured Choice columns take precedence over a text offer. Preserve resident Choice, DateTime, Boolean, and existing session behavior. No effect on providers that do not opt in. Never ask for a draft when policy or resolution does not admit the current value. Revalidate on actual delivery.

The active offer carries the exact display text, horizontal alignment, the optional TextField maximum byte length, select-all-on-capture policy and neutral, pending or invalid presentation. The source supplies all formatting. An incomplete decimal is valid display content. An editing failure is distinct from an unavailable value. Keep actual TextField text layout, highlight, caret, accessibility, IME, clipboard, keyboard and pointer semantics. Use the existing integrated surface and owner-prepared edge with existing validation and focus materials in both palettes. No separate face, simulated overlay, application editor, hidden field or duplicate value beneath a ready editor. No popup or second focus owner is added for a text cell.

### 26.2 Residency and synchronization

Extend the closed resident family at the same bounded current-window cut as §14.2 and HAL-101 §2.5.4.3.1. Use the actual WidgetMountToken of the TextField, CMS role, ordinary tree mount, shared factory, manifest, provider qualification, readiness, pins, retirement and single Layout. There is no composite editor child. The host allocation and clip remain the current HTS body and column geometry. Use ordinary integrated presentation, not embedded text semantics. Unknown, stale, removed, denied, non-ready and superseded observations cannot publish a ready face, accept a hit or address a replacement. Distinguish stale roles from an explicit provider rejection of a still-current draft. Reconcile all admitted resident families together. Preserve a surviving mounted editor, including across data refresh, reorder, palette, and resize. Keep off-window unpinned roles within the existing residency bound. No complete source enumeration for editor creation.

An equal echo must preserve the edit buffer, selection, cursor, scroll, composition and history. Consume a different authoritative projection once at the normal qualified preparation boundary. Never replay, fabricate or resubmit content on synchronization. An initial request to focus and select a particular text cell is consumed at most once against a matching source, RowId, ColumnId and resulting actual eligible visible mount. Apply only ordinary deferred focus and selection policy, without manufacturing Capture, forcing a projection or changing point selection. An unfillable initial request may not survive a settled window and steal focus later.

### 26.3 Input and authority

The direct editing session is the one qualified ordinary TextField session. Forward ordered, owned change, submission and explicit Escape-cancellation proposals at the existing deferred delivery boundary. Bind to the original live source, identity and mount, never row position or the current selection. Revalidate current membership, policy, projection and stable family before delivery and after any provider mutation before reuse. Drop stale payloads. A change passes the exact string once for the provider's raw buffer. Only an explicit submit requests application validation and staging. A valid submit stages once. Invalid input can remain visible and editable. Escape discards only this subject's raw draft by a single qualified provider request. A blur, scroll, hide, availability change, eviction or ordinary Capture leave cannot request either a submit or an Escape. Keep established structural cancellation of the current editing interaction. No other session, commit_cell fallback, forced confirmation or blur commit. The provider may retain the raw draft independently of the interaction and offer it on a later realization.

### 26.4 Relationship to tabular contracts

This feature is internal to the closed ListView. HAL-192 and HAL-193 stay locked. The two optional DataSource methods are data and mutation declarations only. Consumers never furnish a child, factory, renderer, focus handler, edit hook or interaction policy through them. Existing ordinary factories may decline the additional family by default. CMS owns eligibility and bounded mount operations. The cell edges use the same resolved integrated state and allocation as existing families. No new public ListView method or exposed editor handle is required.

The provider's buffer is not an edit session under HAL-174. There is only one active interaction. Preserve all HAL-174 and HAL-175 transitions, cancellation on destabilization and the normal content geometry owner for actual inline edit sessions. No competing on-demand editor for an admitted resident cell. A canceled or terminated resident interaction has no implicit submit. Its published application draft remains data and is independent of whether the editor is still realized. These rules do not change the existing tabular focus intent, selection or notification semantics. They do not give an editor permission to mutate a data source directly.

### 26.5 Proof

Exercise public provider use on an unrelated table and a second independent consumer. Demonstrate one write per legitimate request, rejection, raw partial input, Enter, Escape, Tab, pointer blur, removal, source change, policy rejection, denial, hidden columns, confirmed empty and narrow offers, pinning and retained identity across palette, viewport and order transitions. Verify cell edges, clips and individual editor readiness at ordinary and fractional scroll. Prove the existing integrated controls and candidate/current menu presentation remain operational. Count realized editors at two dataset sizes with equal viewport. Use ordinary native and browser presentation and actual input in the consuming application.

## 27. Stock Choice menu continuity (2026-12-30)

Apply HAL-201's binding cell menu refinement. Keep the current full-cell trigger and its sole prepared perimeter under this contract. The overlay encloses the desktop menu independently. Preserve the same real cell anchor, editor lifetime, grid seams, semantic fills, scrolling and dismissal. Verify distinct current and navigation rows, cancellation, genuine commit, provider re-projection, unrelated display labels, repeated values and a reordered offer. Inspect the real integrated popup in both desktop palettes.

## 28. Passive affixes in resident text cells (2026-12-30)

Apply HAL-101 passive affixes and HAL-188's default-absent text-cell offer inside the same full-cell, direct TextField as §26. The cell edge and editor lifetime remain with the existing owners. No slot for another editor, affix widget, overlay or action. Apply a changed pair in place using the existing qualified mount and synchronization boundary. Reuse normal layout and paint invalidation. Do not reveal labels or stale text from denied, hidden or retired roles. Preserve all earlier public no-affix behavior, visible-window limits and valid interaction pins. Test a real editor with a live raw draft, label change, refusal, cancellation, scroll eviction and reentry, equal echo, column reorder and redaction, including both palettes.

## 29. Current Bool mirrors in ListView (2026-12-30)

For ListView, the ordinary pre-layout resident boundary MUST also bring an existing direct Bool editor to its current accepted checked and availability facts after an in-place binding refresh. A current, readable, unredacted Ready Bool in the same realized identity and layout basis MUST reach that child and the next paint without an unrelated Layout. Use the same capability, policy and factory rules as ordinary ListView Bool reconciliation. The body and its cell MUST agree on the source revision. Project to all affected mounted cells, including changes driven by a different cell or the application. Do not infer a checked value from selection, focus, an event payload or an old visual position.

This is silent synchronization of existing CMS membership only. Use the existing qualified owner, full row and column identity, current direct child and concrete mount lifetime. Release provider and body borrows before applying child work and reject stale work. Equal facts cause no new paint or Layout. Changed facts invalidate the actual child for paint. Preserve ordinary interaction, animation and disable semantics. No additional event, commit, selection, child creation or replacement on this path. No new public role, target, command route, callback or independent mirror owner.

Keep work bounded by the current realized window and current mounted membership. Reuse prepared observations and existing change and basis evidence. No unbounded search, steady-state provider traversal for Bool, synthetic geometry dirtiness for a value change, or Layout from paint. If current membership, shape, eligibility or geometry requires structural reconciliation, use the existing lifecycle. Denied, retired, unavailable, redacted, removed or retyped values do not update a replacement or disclose stale contents. Preserve HAL-189 and all other consumer paths, including §25.

Exercise a real application-driven update after a toggle, unchanged refresh, policy and lifetime changes, and more than one affected row. Verify correct child paint without an unrelated Layout, no duplicate callback, unchanged identity and bounded steady-state work.

## 30. Intrinsic Boolean cell indicators (2026-12-31)

**Status.** Binding presentation change. Restore the intrinsic indicator in §14.3. This supersedes the ListView full-surface Bool paint and row-fill exclusions in §§15–19 and 23, HAL-012 and HAL-347 §11, including the completion column. Preserve authored column widths, the complete existing hit allocation and the single prepared cell perimeter.

**INV-391-BOOL-INDICATOR.** ListView and TreeView Boolean cells use the ordinary centered, theme-sized Checkbox box and mark. Keep the same stock geometry, outline, animation and state material in both palettes as the resident TreeView Checkbox. Clip to the actual allocation. Only the indicator paints its face. Row, selection, context and hover fills continue through the surrounding area. Keep the integrated cell cue without a second focus ring or shadow. An enabled checked mark retains §18.1 contrast against the actual indicator face. Respect authored themes. For a cached Boolean drawn without a resident, use that same indicator presentation at the authoritative endpoint with the existing availability and no interaction or animation owner. Custom editors and custom painters keep their existing precedence.

**INV-391-BOOL-OWNERS.** Preserve real resident Checkbox identity, current ListView and TreeView allocation, ordinary pointer and keyboard handling, permissions, source projection, single commit and §29 synchronization. Keep label, hierarchy, standalone, aggregate and PropertyEditor ownership. No separate icon, check glyph, application override, mounted fallback, row-selection mutation or paint-time source read.

## Numeric constraints on the same resident text editor — binding extension, 2027-01-01

INV-391-NUMERIC-DECLARATION. The prepared HAL-188 input mode travels with the existing text/affix role, source, full cell key, revisions and mount. Install/synchronize that mode on the same real stock TextField without remount, extra provider reads during paint or repeated text replacement. A constraint-only change preserves the current document, cursor, selection, history and IME; it changes admission for later user insertion.

Preserve existing factory implementations through additive defaulted create_text_editor_with_input_mode and sync_text_editor_with_input_mode operations carrying the existing spec, complete TextAffixes and TextInputMode. The Text default delegates to the existing affix-aware operations. A factory not supporting a requested numeric mode declines before construction/mutation; it cannot publish an unconstrained requested numeric editor as ready. The stock factory applies the declared mode through ordinary TextField configuration and qualified synchronization. Existing text/no-affix methods remain valid. This extends the existing closed direct text family only; no provider edit hook or public editor handle is added.
