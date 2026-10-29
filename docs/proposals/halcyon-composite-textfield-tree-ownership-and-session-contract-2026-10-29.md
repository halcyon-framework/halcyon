# Composite TextField: tree ownership and delegated editing session

Date: 2026-10-29
Status: PROPOSED / INACTIVE / NOT BINDING — no implementation authorization
Author: Halcyon Actual
Review/report owner: Daedalus
Final authority and veto: JC

This is ONE proposed integration contract: a stable, real WidgetTree-owned TextField child, with the composite retaining its existing actual Focus/Capture and command policy, and the engine alone mediating a qualified delegated editing session. No alternative integration is proposed. The preceding motion packet at SHA-256 7da7e755f8cc48162283fa7cf513b139861f7436499bc9f2a763dab8de58e98b remains unchanged; its A–F clauses were conditionally accepted as design boundaries only and are NOT activated by this packet.

## 1. Pre-Flight

1. Objective: resolve the concrete Widget ownership/session boundary for ComboBox, SpinBox, Slider and TagInput without weakening HAL-002/002A.
2. Standing objective: reuse TextField editing/presentation and existing WidgetTree, EventRouter, layout, Timeline and Update owners.
3. Role: Actual returns a source-bound contract; Daedalus decides admission; JC retains ownership/veto.
4. Continuation: approval review only; no automatic SPEC activation or engineering successor.
5. Startup: prior complete live mandatory reading retained after exact six-file authority hash rebind; current project-entry and exact constitutional/affected owner clauses reread. Conditional PM and design-intelligence reading retained at unchanged sources. No inherited supervisor report substitutes for source inspection.
6. Governing sources: HAL-002/002A supreme/permanent; HAL-087/101/154/201/206/210/212/276/328, accepted HAL-048 typography and HAL-021/042/354 within their declared scopes; PM-000/014. HAL-190 remains Draft and PM-020 remains Proposed.
7. Authority change: none. All amendment text below is an inactive candidate.
8. Target: halcyon 0.227.9-beta, master 9ef3b3d2; no staged or unstaged tracked changes at entry; three existing proposals protected.
9. Owned artifact: this new document only. No runtime, tests, accepted SPEC, project entry or previous proposal is owned for modification.
10. Invariants: sole WidgetTree ownership, ID-only relations, actual concrete mounts, one Focus/Capture owner, immediate logical editing and existing semantic command order, one canonical Update/Timeline, read-only consuming phases.
11. Forbidden: host-held Widget/borrow, fake child focus facts, hidden registry, copied semantic authority, new clock/router/phase, Layout mounting, delayed commit, changed input semantics or per-widget editing engine.
12. Reuse: real add_child/remove/replace, sealed Deferred wiring, layout_child/set_child_rect, ordinary recursive Update/Paint, existing routed host policies and copied value callbacks. Missing joins are identified rather than asserted available.
13. Dependent boundary: Halcyon only; no Viora/G1/Appearance work or authority transfer.
14. Verification: source/semantic inspection and complete proposal readback only. No tests/build/native jobs in this contract unit.
15. Output: one chosen ownership/session contract, exact integration boundaries, coordinated subordinate amendment candidates, compatibility decision and future minimal oracle.
16. Release/Git/effects: no release/version, commit, push, destructive or external operation. Proposed public compatibility tightening requires explicit owner acceptance.

### Halcyon Pre-Flight

1. Governing scope: four existing single-line composite text-entry regions; A–F remain inactive.
2. Widget policy: each host retains its current resolver/numeric/tag/popup/input policy; the child owns text editing only.
3. Interaction: no new gesture, key mapping, Capture owner or semantic action.
4. Applicable FORBIDs: HAL-002/002A ownership/phase; HAL-101 current embedded restrictions; HAL-328 owner-qualified Capture; PM-014 outcomes; numeric/commit timing laws.
5. Mechanisms inspected: actual tree install and rebuild owner, concrete mount retirement, CMS child precedent, child layout/paint/update, Target-only keyboard route, legacy child dispatch and no-context public methods.
6. Reinvention risk: one TextField implementation and existing timing/text owners; no generic bus or proxy Widget containing another Widget.
7. Demo compliance: no example, Escape, widget appearance or native-launch change.

## 2. Existing capability and precise missing join

| Boundary | Actual current source/interface | Qualification |
|---|---|---|
| Build installation | Public ScreenFrameContext::mount_child, app.rs 8221-8223; public WidgetTree::add_child, widget_tree.rs 1191-1258 | Tree installs the Box, assigns tree ID and concrete mount and calls on_mount. No automatic four-composite child assembly exists. |
| Structural owner | AppRoot::rebuild_active_view, app.rs 9153-9194; canonical call 17880 | Actual construction/rebuild boundary before timed Update. It processes teardown and invokes Screen build. Screen::update is retained value access, not a structural pass. |
| Stable wiring | Deferred and DeferredWiring, deferred_wiring.rs 31-164; Widget hooks, widget/mod.rs 3513-3536 | Existing single-assignment, engine-sealed pre-first-Layout relation. Sealing does not create a child. |
| Real child layout | Public LayoutContext::layout_child and set_child_rect, widget/mod.rs 336/664 | Arrange a child by ID; no direct TextField borrow or host-driven child layout implementation is required. |
| Real child Update/Paint | app.rs 1504-1568, especially 1541-1544 and 1559; Paint recursion 6297-6310 | Child receives its own actual geometry, concrete-mount animation owner and one ordinary Update/Paint. Host must not duplicate them. |
| Mount retirement | WidgetTree::remove_node 1266; concrete retirement 1332; replace_widget_only 3233/3261-3265 | Recycled NodeId or surviving TreeWidgetId does not qualify a successor. No composite session admission is wired to these primitives yet. |
| Keyboard routing | event_router.rs 6210-6219 and route_to_widget 1879-1897 | Current key delivery is Target-only to the focused ID. Ordinary child focus would bypass host commands and invoke host blur/teardown. |
| Legacy dispatch | Public EventContext::dispatch_to_child, widget/mod.rs 1945-1969 | Calls the child with the PARENT context/identity; only inspected production caller is Label. It is not the qualified editing/session or owned-result contract proposed here. |
| Value callbacks | TextField set_on_submit/on_cancel/on_change, text_field.rs 399-425 | Existing local callbacks carry text/notification; retained text needs an owned copy. They do not provide mounted host/child/session qualification or ordered host replies. |
| Draft intents | EventContext::emit_intent and run_deferred_mutation_phase, widget/mod.rs 2418-2444 and app.rs 1594-1620 | Implementation exists under Draft HAL-190; best-effort buffers can drop removed owners. This is not admission for the new join. |

CMS is an actual mounted-child precedent, not a lawful structural-phase shortcut: reconcile_edit_session_owned at cell_mechanics/mod.rs 1255-1382 adds/removes children during PropertyEditor/TreeView Body Layout. HAL-260A INV-PE-TREE-DEFERRED line 718 and section 14.2 lines 1120-1122 prescribe that behavior, but HAL-002 sections 3.2, 3.8 and 4.2 forbid Layout-time structural mutation. This unit neither copies that permission nor modifies PropertyEditor/TreeView/CMS. Their ordinary TextField motion remains already covered; this separate source/authority discrepancy is exposed once for its owner.

**Determination:** existing primitives support real tree ownership, identity, geometry and ordinary Update. They do NOT already provide automatic composite child assembly, qualified host-to-child input delegation, same-operation owned edit replies, or compatible runtime draft operations. New narrowly scoped subordinate authority and mechanical engineering admission are required; no additional constitutional exception is proposed.

## 3. Exact central ownership/session candidate

Proposed placement: HAL-101, new section 2.4 immediately after section 2.3. Adopt only as a coordinated package with section 4 below and the independently reviewed motion boundaries; no paragraph is presently effective.

### 2.4 Tree-owned composite text entry

**INV-101-CT-OWNERSHIP.** ComboBox, SpinBox, Slider and TagInput shall not own, retain or borrow a TextField Widget. For each existing text-entry role the engine's WidgetTree construction owner installs at most one real TextField child. The host stores only its sealed copied structural relation, its own semantic state, immutable owned observations and owned configuration/command values. The child alone owns its text document, cursor, selection, editing history, IME/cache state and TextField presentation. No wrapper Widget may own the child instead. Temporary construction creates the child directly for immediate transfer to WidgetTree, never inside a host field or callback capture.

**INV-101-CT-INSTALL.** Install the host and its fixed internal text-entry child during the existing construction/rebuild boundary, complete the role relation before first Layout, and seal it under HAL-154. Apply this to root and child installation and true host replacement; no event, Widget Update, Layout or Paint creates/removes an editor. Editing entry/exit changes session eligibility, not tree topology. The stable child survives ordinary popup close/edit-mode exit when existing buffer policy requires preservation. Its inactive role contributes no independent focus/tab stop, hit target, caret or motion demand. Presentation uses the existing host shell and borderless child text region; no visible alignment, padding or baseline change is admitted.

**INV-101-CT-IDENTITY.** The engine qualifies the relation by tree lifetime and BOTH actual concrete mounts, plus one nonrecycled editing-session generation. Session generation distinguishes successive uses of the same child and is not a routing ID. Rebuild/replacement retires old association and handles before any successor Update. Replacing/removing the registered child is a composition-owner transaction, never an unobserved substitute or automatic successor rebind. An incomplete, mismatched or retired role cannot enter live operation. Same-instance Layout take/restore preserves mount lineage and does not restart a session. Required child wiring cannot be changed after seal.

**INV-101-CT-CAPTURE.** The host remains the SOLE actual framework Focus/Capture owner under its existing category and mode policy. The child is not independently focusable/capturable and gains no separate tab stop. The engine may delegate only the host's currently authorized text-entry operation to that exact live child/session. The delegation contains current host owner/domain/window/activity/availability and child/session identity; it is neither a second Capture nor a widget-local mode mirror. Host popup browsing, numeric stepping, track drag, chip activity or focus alone does not grant text delegation. Suspension, focus/Capture loss, mode exit or wrong-session evidence revokes it before further delegated input or presentation is admitted. Restoration alone never resurrects an old session or leg.

**INV-101-CT-FACTS.** Actual FrameworkAppearanceFacts remain truthful: the host is focused/captured and the child is not. A DISTINCT engine-qualified editing-delegation fact may authorize this child's editing/caret/blink/motion; it must not set child focused/captured appearance bits to impersonate ownership. The fact is scoped to the real child context and current session and consumed together with the child's own geometry and availability. The host remains responsible for its one complete outer focus/Capture cue; the child emits no duplicate outer cue. Missing or invalid delegation is canonical inactive/static presentation, not inferred permission.

**INV-101-CT-ROUTING.** Preserve existing input-owner decisions and original fused/key/text/pointer provenance. The host's existing mode/loading/region policy selects whether an input is its own command or an authorized text operation. For a text operation the existing engine router alone resolves the registered child and supplies a fresh child-identity context with actual child-local geometry and the explicit delegated authority. Focus, keyboard and pointer requests refer to the true host input owner; child identity remains the source for child geometry, editing and invalidation. No host gets a child reference or supplies fabricated context facts. Pointer forwarding remains gated to the real text region and existing gesture policy; no duplicate delivery, ancestor leak, invented repeat origin or input replay is admitted.

**INV-101-CT-RESULT.** A delegated edit completes as one bounded engine-owned operation under the existing routing authority. After ending the child's borrow, return an OWNED, source/session/revision-qualified result before the host consumes input text, refilters, recomputes ghost completion, resolves a commit, emits a callback or processes a later dependent event. Preserve immediate logical editing and existing same-batch order. The host's retained draft observation is a read-only value projection of that exact result, not a second editable document or authority. Rejected/no-op results remain explicit; stale, denied, retired or unavailable-child outcomes cannot be reported as accepted edits. No best-effort drop, shared mutable child model, later-frame queue or old snapshot substitutes for a known current result. The two owner borrows must remain separate engine scopes; no host callback may retain or receive peer state.

**INV-101-CT-COMMANDS.** Enter, popup/list navigation, numeric commit/cancel/step, tag creation/toggle, Tab and engine-owned Escape keep their current owning policies. Ordinary standalone TextField Enter behavior shall not override a host command. Engine-mediated clear/reset/seed operations complete before the next dependent host command and return a new qualified observation. Programmatic replacement is a static presentation boundary and preserves the existing operation's cursor/selection/history-reset disposition; it is not a new smooth edit class. ComboBox popup close without commit preserves text. TagInput's explicit commit-and-clear remains immediate. Numeric state, domains, parsing, clamp, emission and edit-start value remain host-owned; child text never becomes numeric authority. No command is delayed until an animation ends.

**INV-101-CT-API.** Construction-time methods may configure owned initial text/filter/presentation props without constructing or retaining a child Widget. Once mounted, any operation requiring child state must execute through the qualified owning-tree/session operation and synchronously return its actual applied/rejected/stale/retired result before a dependent read or command. An unqualified self-only setter cannot silently queue, replace a peer, publish requested text as applied text, or synthesize a success. Existing no-context draft replacement/force-commit compatibility must be explicitly reconciled and affected callers migrated; this is an intentional proposed public compatibility tightening, not a claim of unchanged API shape. Pure host-owned value/options/policy changes remain under their existing semantics, but any dependent child synchronization uses this same owner boundary. Read access may retain an owned exact observation; it cannot return or retain a borrow into the child.

**INV-101-CT-LAYOUT.** The host arranges the sealed real child by ID through ordinary LayoutContext child APIs using the same intended input region, origin, font/scale, clip, alignment and scroll geometry. Layout does not install children, read/mutate peer editing state, execute pending semantic commands or publish motion. Ordinary engine Paint traverses the child with its own real geometry and inherited clip/scroll scopes; the host shall not call TextField paint or paint a second input/caret. Changed or ambiguous geometry/source suppresses obsolete motion at first consumption and retires it at the next lawful Update. Chip reflow, ghost source changes and numeric centering do not imply new motion eligibility.

**INV-101-CT-UPDATE.** The real child receives exactly one canonical engine-timed Widget Update, its existing concrete-mount animation owner, own geometry and qualified session facts. The host does not forward a second Update or aggregate a private child Timeline. All text/session semantic transactions settle at their existing routed or lawful deferred owner boundary before the affected Update; Update changes presentation only. Child Layout/Paint consume immutable projection. Existing Timeline, cancellation/failure, narrow invalidation, source bounds and no-backlog laws remain. Host retirement and session exit revoke child eligibility and retire its presentation through existing engine/Update lifecycle; no successor inherits an old source or handle.

**INV-101-CT-MOTION.** Only after separate joint activation of the reviewed motion scope may the registered child use it. This is the exact scoped exception to section 2.3 and sections 8.4.1-8.4.5's SAME-TextField actual Focus/Capture, non-embedded/standalone and other-widget exclusions: current engine delegation from the true host may qualify the real child/session without falsifying child appearance ownership. All other operation, source, geometry, IME/password, selection, plain-mode and repeat conditions remain. Navigation remains 65 ms; P6 end edits remain 60 ms; P7/P8 range bounds/timing remain unchanged. Centered SpinBox/Slider content stays ineligible for left-aligned P6/P7; this contract admits neither alignment changes nor centered reveal/conceal. Default/explicit plain settings persist across sessions.

**INV-101-CT-NO-USE.** An inactive, plain, password, composing, unavailable, nondelegated or otherwise excluded child with no channel to retire short-circuits motion work before motion-specific scans/shaping/source allocation/Timeline admission. The stable child still has ordinary baseline tree lifecycle; no claim of zero total child work is made. Only actual unsettled admitted effects contribute motion demand. Capture retention after delegation ends is not invisible child animation demand.

**FORBID-101-CT.** No host-owned Widget or peer-state reference; no copied parent context masquerading as the child's; no fake child focus/Capture; no implicit rebinding by NodeId/TreeWidgetId; no Layout installation or semantic settlement; no hidden/global registry or general bus; no new router, clock, frame phase or second Update; no delayed/guessed edit, callback or numeric/resolver/tag semantics; no per-host shaper/caret/motion engine; no unapproved public compatibility change or native-conformance claim.

## 4. Exact coordinated subordinate changes

These are exact inactive insertion/replacement candidates, not edits to adopted sources. HAL-002/002A remain byte-exact. The historical A–F packet remains byte-exact and inactive; its appearance boundaries do not supply any missing mechanism below.

### 4.1 HAL-154 — append to SECTION G before SECTION H

For HAL-101 section 2.4 only, engine construction/rebuild assembles the fixed TextField child role and completes its copied node relation before the first Layout seal. The host does not accept or retain the child's Widget value. Editing sessions never mutate sealed structural wiring. True composition replacement installs a new complete relation at the same lawful structural boundary; a stale registered child cannot be replaced or rebound beneath a live sealed host as if it were the old editor. This scoped clause creates no Layout-time installation permission and does not change the general Deferred invariants.

### 4.2 HAL-328 — replace the paragraph beginning “The embedded TextField is NOT independently focusable” in section 11.3

The tree-owned TextField editing child is NOT independently focusable or capturable. SpinBox remains the actual Focus/Capture owner. Only the engine may delegate text entry to its current qualified child/session under HAL-101 section 2.4; it supplies the child's real geometry/context and existing text-engine capability. SpinBox owns numeric/mode commands and shall not own, borrow or manually manage a TextField Widget. This structural reconciliation does not change the currently admitted numeric-versus-direct-text command policy.

### 4.3 HAL-328 — insert after the per-widget Enter lists in sections 11.4 and 11.5

Section 11.4 addition: TagInput's HAL-101 section 2.4 text-entry child does not become a second Focus/Capture owner. TagInput retains its existing Category-D capture, tag/popup policy and command interception. Engine-mediated delegation executes text operations and settles an owned current result before dependent host actions in the same routed batch. The ordinary standalone TextField's Enter/cancel lifecycle cannot replace TagInput's existing semantics. Engine Escape ownership and existing capture-release rules remain unchanged.

Section 11.5 addition: ComboBox's HAL-101 section 2.4 text-entry child does not become a second Focus/Capture owner. ComboBox retains its existing Category-E capture, popup/resolver policy and command interception. Engine-mediated delegation executes text operations and settles an owned current result before dependent host actions in the same routed batch. The ordinary standalone TextField's Enter/cancel lifecycle cannot replace ComboBox's existing semantics. Engine Escape ownership and existing capture-release rules remain unchanged.

### 4.4 HAL-328 — append to section 12.1, and append a cross-reference paragraph to section 14

Section 12.1 addition: HAL-101 section 2.4 admits a separate engine-owned editing-delegation fact for one real tree-owned TextField child of ComboBox, SpinBox, Slider or TagInput. It qualifies the exact host Capture/domain, both concrete mounts and current editing session. It does not alter actual FrameworkAppearanceFacts, focus, mode or capture ownership. Child caret/blink/motion may consume only that qualified fact together with child-owned geometry and availability; the host supplies the one complete outer focus/Capture cue. Inactive, missing, stale or retired delegation cannot be treated as child Capture or repaired by a local boolean.

Section 14 addition: The four HAL-101 section 2.4 hosts retain the sole actual Focus/Capture owner while the engine delegates only their authorized text-entry operation to the registered real child. Internal text delegation is not a child focus owner, another tab stop, copied host geometry or permission for peer access. Apply section 12.1's distinct delegation facts and one complete cue projection.

### 4.5 HAL-201 — replace two rows in section 10 and add one paragraph after the table

Replace the Input Text Buffer row with: Input Text Buffer — WidgetTree-owned TextField child; ComboBox retains only source-qualified owned draft observations.

Replace the Rendering row with: Rendering — ComboBox shell/popup and ordinary engine traversal of the tree-owned TextField child, under their respective owners.

Add: HAL-101 section 2.4 governs the fixed text-entry relation, engine-mediated operation/result ordering and runtime draft API boundary. ComboBox still constructs ResolverInput and owns popup/highlight policy; the resolver/adapter retain all existing semantic authority. Section 6.2's text preservation across close remains binding: retiring delegation or animation does not clear the buffer. A successful resolver command may reset the child only through the qualified engine-owned operation, without replacing a host-held Widget or retaining a child borrow.

### 4.6 HAL-206 — replace INV-G1 body; append to INV-G2 and INV-G3

INV-G1 replacement: Text editing events selected by the existing ComboBox policy are delivered exactly once through the engine-owned HAL-101 section 2.4 session to the registered TextField child unless explicitly blocked by existing loading rules. A complete owned current result settles before ComboBox's next dependent text/commit action. No host holds or calls a TextField Widget directly, and no host context impersonates child identity or geometry.

INV-G2 addition: The engine-mediated route preserves the original pointer/multiclick facts, actual child-local coordinates and text-region gating; it does not replay or synthesize the event.

INV-G3 addition: Preserve Space passthrough through the same qualified route without duplicate character delivery; no input-provenance inference is admitted.

### 4.7 HAL-210 — replace the final paragraph of INV-C2; append after INV-C3

INV-C2 replacement: Value editing must reuse one real WidgetTree-owned TextField child and the HAL-101 section 2.4 engine-owned session. The Slider retains its own committed scalar, domain, edit-start state and existing explicit commit/cancel policy, with only source-qualified owned draft observations. It shall not introduce or own another text editing mechanism.

INV-C3 addition: The host-painted value label remains non-Widget display content under this existing rule. The separate active text-entry child is a tree-owned editing role governed by section 2.4, not the optional display label. Its alignment and the numeric meaning/commit policy are unchanged. This clause does not activate the separate text-motion timing exception or admit centered P6/P7 content presentation.

### 4.8 HAL-212 — insert after INV-A3, before Invariant Class B

**INV-A4: Tree-owned text entry.** When direct text editing is supported, SpinBox uses the stable WidgetTree-owned TextField child and qualified engine session of HAL-101 section 2.4. SpinBox owns numeric value/domain, edit-start state and existing explicit parsing/commit/cancel/step behavior, never the child's Widget or editing state. Owned draft observations are not numeric authority. Runtime force-commit and draft replacement must use the explicit qualified owner boundary before emitting their result; no silent queue or stale draft is permitted. Numeric alignment, immediate exactly-once value emission and INV-A3's prohibition of animation toward numeric values remain. The separate motion extension remains inactive until jointly adopted.

### 4.9 HAL-276 — replace ARCH2, ARCH3 and ARCH4 bodies in section 3

ARCH2 replacement: TagInput owns the visual shell, host semantic policy, chips and ghost-completion projection. WidgetTree alone owns its one real TextField child for single-line text entry. The host retains a sealed copied relation and source-qualified owned observations, never a TextField Widget or child-state borrow. Engine traversal paints the child; TagInput shall not call inline_input.paint or render another input caret/text implementation.

ARCH3 replacement: Ordinary Layout arranges the real text-entry child in the remaining region after chips through the existing child layout/rect APIs. It does not create/remove the child, settle semantic commands or borrow child editing state. Paint consumes the actual child geometry; changed chip inset or incompatible source/geometry suppresses old motion canonically. No Paint-computed semantic region is published as pre-Update authority.

ARCH4 replacement: Existing TagInput policy owns its intercepted tag/popup commands. Text operations are delegated only through the engine-qualified section 2.4 session. Each operation's owned current result settles before refiltering, ghost recomputation, tag creation/toggle/clear, callback or next dependent event. Preserve original input provenance and current same-batch command order; no host direct handle_event call, child reference or next-frame value substitution is admitted.

### 4.10 HAL-276 — exact remaining reconciliations

In UI1, replace “ONE text input field (embedded TextField)” with “ONE real WidgetTree-owned TextField child under HAL-101 section 2.4”. Keep the remaining input/popup policy.

Replace UI2 step 1 with: The engine admits the current delegated text session and notifies the real child under section 2.4; its qualified caret becomes available without creating independent child Focus/Capture. TagInput does not call the child's capture/focus callbacks directly.

Replace AN1 with: The host reports only its actual host-owned unsettled effects. The ordinary engine traversal separately observes the real child's Capture-qualified blink and admitted motion demand. Inactive delegation cannot sustain an invisible caret channel, and the host shall not invoke or duplicate child needs_animation/Update.

Replace AN4 with: An intercepted host key may issue an owned caret-activity request through the same current engine-qualified session before the next dependent presentation. The child alone resets its blink through its lawful existing activity owner. No host calls a child method or supplies invented activity/Capture facts.

Delete only `inline_input: TextField,           // embedded, borderless` from section 19's illustrative state model. Immediately after that model's closing code fence insert: The host stores a sealed copied child-role relation and source-qualified owned draft observations/configuration values under HAL-101 section 2.4. The TextField Widget/document/cursor/selection/cache/history/IME/presentation reside exclusively in the real tree child. This is a state-ownership contract, not a prescribed new Rust type or public schema.

### 4.11 PM-014 preservation and proposed new PM-023 record

Do not erase or weaken PM-014's history or prevention outcomes. PM-000 forbids weakening a PM through an ordinary local exception. The live PM inventory ends at 022; proposed identifier 023 is not reserved or activated by this document.

Exact proposed PM record body, title “Composite Editor Widget Ownership and Duplicated Lifecycle”, status PROPOSED/INACTIVE pending joint acceptance:

The observed source pathology is a host directly containing a TextField Widget outside WidgetTree and manually replicating its lifecycle. A stored node ID followed by direct peer access, a parent context reused as child authority, or an extra host-driven child Update does not correct that ownership failure. For the expressly admitted HAL-101 section 2.4 path only, the engine owns the actual child and delegated session; no host manually implements peer lifecycle. Preserve PM-014's four outcomes: current owner-qualified keyboard Capture before editing, cache metrics from the real text/font/width owner, pointer forwarding gated to the actual text region, and complete caret/selection/motion cleanup on exit. Their new mechanism is the qualified tree/engine owner, not manual host calls into a peer Widget. Legacy embedded paths remain subject to PM-014 and gain no exception or new feature permission. No native failure or conformance result is asserted by this source-based record.

## 5. Public compatibility and migration boundary

This proposal preserves native editing and host command semantics; it does not promise source-compatible unrestricted cross-widget APIs.

- ComboBox input_text currently returns a borrow into its owned TextField (809-810). Under the proposed contract it may return only a borrow into the host's owned exact current observation. It cannot expose child storage. Same-operation engine settlement is mandatory before dependent calls.
- ComboBox set_input_text currently replaces its own concrete field (816-818). Runtime editing-draft replacement after mount must instead be an owning-tree/session operation. Construction-time initial props remain host-owned values. A pending requested string must never be reported as already applied child text.
- SpinBox force_commit currently reads the embedded document without any owner context (349-354). The qualified runtime operation must establish the exact current draft before parsing/emitting; a self-only signature cannot be presumed sufficient. No private child lookup or stale copy preserves the contract.
- There is a real live dependent caller: cell_editor_factory::sync_combo_box_editor, lines 117-132, receives only &mut dyn Widget and calls set_input_text on an already mounted choice editor. It is not a constructor-only inventory. Its display-projection case and any child-dependent runtime mutation need explicit owner-correct admission/migration; do not silently convert it to a delayed draft write. No changes to ordinary PropertyEditor/TreeView String/Integer/Float editors are required.
- Agent initial construction and ordinary unmounted factory construction may continue supplying owned props. Existing host-only committed-value/options operations retain their own authority; if they depend on current child text, they must cross the new qualified boundary explicitly.

The REQUIRED compatibility decision is acceptance of the explicit qualified runtime operation boundary above, including the necessary source/API migration. No exact Rust method/error spelling or dispatch/storage representation is chosen here. If preservation of every current no-context post-mount signature is mandatory, that is an additional unresolved constraint; it cannot be satisfied by claiming existing transport or by silently changing synchronous behavior. This packet does not authorize that compromise.

## 6. Bounded migration transaction and proof oracle

The single future engineering unit, only after approval, must jointly reconcile the four host fields/constructors, tree construction/root/true-replacement integration, sealed child roles/session ownership, qualified router requests/results, context/delegation facts, TextField subordinate-role behavior, canonical child geometry/lifecycle and directly affected runtime API callers. No intermediate state may claim constitutional compliance or activated embedded motion while a host-held Widget, fake Capture, Layout installation or peer access remains. A–F timing/scope activation remains a separately attributable owner decision, not an automatic effect of this proposal.

Acceptance must show: one actual tree-owned child; no host Widget/borrow; fixed sealed wiring and fresh concrete/session identity; original host Focus/Capture/category/outer cue; no independent child tab/hit/capture; original same-batch text/commit/refilter/clear/callback order; correct pointer/IME/selection/clipboard/undo behavior; immediate truthful runtime property results; one ordinary child Update/Paint; engine cancellation on replacement/removal and session loss; same-instance layout-lease preservation; canonical geometry fallback and plain/no-use demand. Negative cases are only those reachable through these actual intended paths. Centered numeric P6/P7 remains excluded.

Source proof/test owners to reuse after admission: colocated TextField motion/capture tests; ComboBox joined-Capture tests; src/tests/slider_value_field_side.rs; TagInput colocated and existing cursor geometry tests; focused widget-tree mount/replace tests; actual canonical App owner order and externally compiled public constructor/runtime-operation paths. One proportionate focused owner smoke and necessary compilation receipt precede JC native evaluation; no broad repeated suites or native acceptance is implied now.

## 7. Bindings and preservation

Full SHA-256 bindings at unchanged HEAD 9ef3b3d2:

| Source | SHA-256 |
|---|---|
| AGENTS.md | 66d3a0842f60bf12b34382b20b877a19dfa778e0a2dac972d3c126e3ad6f13a5 |
| PRE-FLIGHT.md | 12f1bfecccbac7170a88aaa2d55a5c176686d251b40d25bdeb97258b86087636 |
| docs/ENGINEERING.md | 24e9edcccf85d2b0db2f4dac905c943fc234fd217df691e981814c391906b624 |
| PROJECT-ENTRY.md | 1491b06f1fb510ac32663960f154d50d1fdd57d8e98d5be60310052f24cc7e39 |
| HAL-002 | 8b1c3f3217ecfffb7b06502dce17e70984887f403afba59d023bacfed56f46db |
| HAL-002A | f6ab1927a311c5945bc224860d642834d4edde5c3371ead6a0576d8ffb05cc56 |
| HAL-087 | 08590dcdc8d4a659ecd56f70c118c7e2fd4633c7ebbc20f090b9e6ca17085a80 |
| HAL-101 | a1e1b8fceb87de6ad5cf4c521fde2d2b411725ff53f183438a1b48eecac2571a |
| HAL-154 | 9ff3e1905b331c9e48c207d7da68be5b1a83ba103242ccc9edabb8b27a2fea48 |
| HAL-201 | c4bf2a9656f5420b0cca2504069b4f35c0a8d10c8da560d312c2f460479c6e08 |
| HAL-206 | 2c8903dfa5c2175d095a0b2698447a50681f4c3c530322230114302f58e3e5b1 |
| HAL-210 | 137b58aa03432c6cf0758785b8ca272d28f94619bf5023506bee7c56927c1ef5 |
| HAL-212 | 998287637c27721cdc3206cdbff2559ad0313b283f759e9c521184f696bf19f7 |
| HAL-276 | 5c9520a70a276156bbf60ff5a8ce48aa8240bbb9ce3293f8e3fa356ff3055d0b |
| HAL-328 | 81ee5ab37cfb94561941e90ac9f0ccc071f8d100aeab8a21decd8e2924005027 |
| HAL-190 (Draft only) | 16d7d8da4db3fcfe922b0fc29b99690f78e9222310e99a90da94fe540ff6d75b |
| HAL-260A (phase-clash evidence only) | 1a1f5e9158d50223bfe41c670bd447f460ba8c05ee2dda556403b1ef96787a8e |
| src/core/app.rs | 9ee5d0f6750ff5d83e5624b9ad1502f86b403114d660f8aac2b124ee309b7136 |
| src/core/widget/mod.rs | c1b509a32ab2e9f1d54488af0d18723b7c2288296458ce5b7bdef8c1ce5f62ea |
| src/core/widget_tree.rs | a08fc3c2e17bb4babfa3f020d5e375aa6feba6c31af06e8b4ffd08b4ec8bb9e2 |
| src/core/event_router.rs | 7729a7dd55118270c0fdc49137046f7b80be9ed04630a31471477c191b957115 |
| src/core/deferred_wiring.rs | 674f088d1157c028bedfc0589a6ed5cf0d2afbe82cf324bbac87b445f0064767 |
| src/widgets/text_field.rs | dea11f91fab97dd8ba0903978f41370710a8da0c7f16aba8f4169adf4d13b3c3 |
| src/widgets/combo_box.rs | 6c4261b6eaa719e85a415cb23c298901eca02ad33431526bc664295fee68cef1 |
| src/widgets/spin_box.rs | 44a47afdaeed0fbb912a6298dafd6804f0876e6ecf94d432dca15272b562e3fa |
| src/widgets/slider.rs | 055df006f7b3e23d31b02b053bd54fbdca8bd95418fc9624191b0d1e9aff4b73 |
| src/widgets/tag_input.rs | 952fc905f6fc1cb1f330a2b528f30d6e69bfce0edf174a5a2860328cf06695f6 |
| src/widgets/cell_editor_factory.rs | 34d56289a9813adc62b8d6b250edf282525b3eb6bb42d44dcc9724b58a39a6aa |
| src/engines/cell_mechanics/mod.rs | 72acf92e89904ab6d806e6d5a6be0eda930da03e530a370991fe2bec0cfc6234 |

Only this new inactive artifact is produced by this unit. No accepted authority, source, tests, examples, G1, Appearance, PM-022 or existing proposal is changed. No runtime feasibility, compilation or native conformance result is asserted. Required next authority is Daedalus/JC approval or rejection of this exact ownership/delegation/ordering and public compatibility contract; implementation remains unauthorized.
