# Composite TextField engine transaction — engineering admission request

Date: 2026-10-29
Status: PROPOSED / INACTIVE / NOT BINDING / NO IMPLEMENTATION AUTHORIZATION
Actual:
Required review/report destination: Daedalus
Final owner/veto: JC

This packet proposes ONE concrete engine transaction for the architecturally accepted direction: stable real tree-owned child, host sole actual Focus/Capture, engine-qualified delegation, synchronous owned results and ordinary child geometry/Update/Paint. It does not activate that direction, the earlier A–F motion clauses, or any Draft. Names below are proposed interfaces, NOT existing callable APIs or compiled Rust declarations.

Correction attribution — 2026-10-29: supervising Daedalus approved the closed transaction/interface and ownership model reviewed at SHA-256 f3ca9f63549b3b98429679b4e7a091f28245d3e455e2a3b808cf50d029b98a2b, requiring readiness gating to affect only the unready role and its dependent input/publication. This correction changes only this existing inactive packet; the original creation pre-flight below remains historical. The corrected normative bytes require separate binding acceptance before source engineering. JC retains final veto.

## 1. Pre-Flight

1. Objective: close child operation routing/result, construction and runtime factory-sync admission with separate scoped Widget borrows.
2. Standing objective: constitutional composition using the current TextField/input/text/Timeline owners, with immediate logical editing and original host semantics.
3. Role: Actual proposes exact engineering boundaries; Daedalus decides admission; JC retains veto.
4. Continuation: return for review before code or binding-document edits; no automatic successor.
5. Startup: the complete prior mandatory readings are retained only after current exact AGENTS/PRE-FLIGHT/ENGINEERING/PROJECT-ENTRY/HAL-002/002A hash matches; current exact governing owner/source clauses were independently inspected.
6. Authority: permanent HAL-002/002A, scoped adopted HAL-101/108/128/151/154/201/206/210/212/276/328/354 and HAL-026 Final. HAL-079, HAL-190 and HAL-319 are Draft; source comments do not adopt them. Prior conditional design approvals are not active law.
7. Authority change: NONE in this unit. Exact candidate text is in section 8 only.
8. Target: halcyon 0.227.9-beta, master 9ef3b3d2; tracked clean, four prior untracked proposal files at entry.
9. Owned artifact: this one new inactive proposal. All runtime, tests, examples, accepted SPECs, project entry and previous proposals are protected.
10. Invariants: sole tree ownership; real mounts/session; host actual Capture; original event provenance and callback order; owned results; one canonical Update/Timeline; no read-phase structural/semantic mutation.
11. Forbidden: peer borrows, copied parent context, fake child appearance, recursive routing, replay, delayed accepted edit/result, new clock/phase/global/bus, unapproved API or readiness change.
12. Reuse: existing router Target dispatch, request collection, tree installation, sealed relations, owned factory props, current provider reads, canonical child traversal and cancellation.
13. Dependents: Halcyon only; no Viora, G1, Appearance or unrelated editor migration.
14. Verification: source/semantic inspection and document readback. No tests/build/native process now.
15. Completion: exact interface/transaction, callback stages, construction and sync boundary, authority candidates, finite integration oracle and explicit new readiness decision.
16. Release/Git/effects: no release/version, commit, push or external operation. Public compatibility and first-realization readiness remain explicit proposed owner decisions.

### Halcyon Pre-Flight

1. Scope/read: four composite single-line editing roles and their actual ComboBox factory dependency; exact owner clauses inspected.
2. Widget policy: unchanged logical editing, resolver, numeric, tag, popup and capture policies; source discrepancies are named rather than silently resolved.
3. Interaction: no new key, gesture, Capture owner or synthetic input.
4. FORBIDs: permanent ownership/phase law, truthful HAL-328 facts, HAL-108 centralized policy and atomic availability, HAL-128 pointer provenance, HAL-354 Update/invalidation.
5. Existing mechanism: source map below; no claimed complete current child transaction.
6. Reinvention: one closed four-host adapter, not a general continuation/event bus, model registry or per-widget editor engine.
7. Demo: no example/Escape/appearance change; native visual quality remains unexecuted.

## 2. Rebound source facts

| Source | Actual fact and limit |
|---|---|
| event_router.rs 1528-1600 | Router borrows the host node, creates EventContext and calls handle_event; requests are processed through 1858. The host/context are still live in the existing implementation. New extraction/end-borrow boundary is required. |
| widget/mod.rs 1945-1969 | dispatch_to_child passes the SAME parent context/widget_id and returns bool; this is not the new transaction. |
| event_router.rs 6210-6219 | Keyboard goes to focused ID at Target. The host must remain the actual target/command owner. A private continuation cannot replay handle_event. |
| widget_tree.rs 1109/1191/3233 | create_root/add_child/replace_widget_only install Widgets. on_mount takes no tree context. Replacement preserves existing children, so editor-role retirement must be explicit. |
| app.rs 9153-9194,17880 | Existing build/rebuild owns structural installation before the affected Widget Update. |
| app.rs 18042-18051 | Existing deferred/composition execution is physically before scene/Update/Layout; HAL-190/319 comments do not adopt those Drafts. The new narrow lane needs its own adopted authority here. |
| app.rs 1504-1568 | Actual child gets own mount-qualified Update context and geometry once; parent Update precedes child Update. |
| cell_source/mod.rs 381-384,418 | ComboBoxCellEditorSpec owns current string/options. Existing factory sync takes only &mut dyn Widget and spec; no tree/session context. |
| cell_editor_factory.rs 117-132 | Live sync changes options, then calls set_input_text, then disables text input. set_input_text replaces the host-held TextField. |
| cell_mechanics/mod.rs 1010-1106 | The actual sync caller and choice-pool add/remove run during Layout. ListViewBody::layout_content calls it at body.rs443. Not constitutional installation or semantic-sync permission. |
| list_view/core.rs 961-985; body.rs384-397 | Current cell realization and new visible-row discovery occur during Layout after geometry. They cannot be asserted known at the earlier deferred cut. |
| DataAdapter::read_cell767/capabilities778 | Direct current provider reads do not require Layout. They can qualify already-mounted keys at an admitted earlier owner cut. Ready/Pending/Denied/Error/Missing are distinct; display placeholders are not canonical choice strings. |

The prior architecture packet is unchanged at aa4911e8c31a2b0d589f6ae25d768f5de510e79107964ab5d1605c575b179b76. It fixes direction, not these missing mechanics. There is no current public synchronous owner context or factory-sync collector proven by juxtaposing existing APIs.

## 3. Proposed interface surface and ownership

All interfaces in this section are NEW proposed admissions. Their scope is the four named built-in hosts only. A private implementation module in core owns the transaction and is reached by existing EventRouter/App/WidgetTree owners. No additional Widget trait event protocol, general user-defined continuation, executable closure queue or generic peer-access capability is admitted.

| Proposed interface/data | Visibility and exact meaning |
|---|---|
| CompositeEditorId | Public opaque owned relation handle; private constructor; binds tree lifetime, host and child TreeWidgetIds and BOTH concrete mounts. Resolving a new handle is an explicit current-owner operation, never automatic rebinding of an old handle. Session identity is separately checked at execution. It grants no Widget reference. |
| CompositeEditRequest | Crate-private one-slot EventContext request: current operation, fixed host-kind continuation tag and owned parameters. Target is implicit in the current registered host; no arbitrary peer target. It cannot retain an Event/context/tree/Widget borrow. A second request in the same host stage is an explicit error. |
| CompositeEditOperation | Closed private set: ForwardCurrentInput, ObserveAndActivity, SeedForEntry, SeedForEntryThenCurrentInput, ClearAfterTagCommand, ResetAfterResolverCommit, RetireDelegation. ForwardCurrentInput uses the engine's original current input, not a copied/replayed/synthetic event. ObserveAndActivity may combine the original key's required blink activity with a fresh snapshot in one child borrow. The combined entry operation may initialize the child and perform the already-authorized original pointer operation in that same child scope, only after actual host activation. |
| CompositeEditSnapshot | Fully OWNED applied text, document revision, canonical cursor/selection values and source relation/session qualification. No layout/glyph/context references. At most the currently needed snapshot and existing bounded visual source are retained; no transaction history. |
| CompositeEditReply | Definitive operation outcome plus owned snapshot when available, final handled/policy disposition and narrow child invalidation/directives. Outcomes distinguish Applied, Unchanged, DeniedConsume, DeniedBubble, Stale, Retired, Unavailable and WrongPhase/Reentrant. A terminal failure after a host action records the reached stage and whether its existing callback/action already occurred; it cannot fabricate reset or replay the action. |
| resume_composite_edit | Private closed adapter for ComboBox/SpinBox/Slider/TagInput. Receives only owned reply and fixed continuation tag under a newly scoped host borrow. Returns Done or one explicitly typed final child reset plus final host continuation. It is NOT handle_event and cannot reenter EventRouter. |
| CompositeEditorOwnerContext | Public borrow-limited engine capability, supplied only inside the existing post-route Screen::flush_pending_actions owner boundary, or privately to the same App deferred executor. It contains explicit exclusive resource borrows, not a hidden global or stored raw escape. It is unavailable during Screen handle_input, Widget callbacks, Update, Layout, Paint, custom preparation or recursive owner calls. |
| ScreenContext::with_composite_editors | Proposed public scoped entry during that post-route flush only. The closure receives CompositeEditorOwnerContext, never mutable child/host Widgets. While active, the context's ordinary tree access is unavailable so it cannot alias the same mutable tree. Other ScreenContext uses return WrongPhase/Unavailable rather than silently queueing. App's internal flush plumbing must explicitly supply the live tree/router/domain/text engine; the current ScreenContext does not already contain this capability. |
| Owner context operations | resolve(host TreeWidgetId), snapshot(id), replace_text(id, owned String), force_commit(id), sync_combo_box(id, owned ComboBoxCellEditorSpec), set_tag_items(id, owned Vec<TagItem>), set_tag_policy(id, TagInputPolicy). Each is synchronous, revalidates exact current relation/session and returns owned applied or typed failure. Numeric return values/callback counts remain those of the existing host policy. No operation returns &mut Widget or reports queued intent as applied state. |
| CellEditorFactory::sync_combo_box_editor | Proposed replacement contract: receives the owning CompositeEditorOwnerContext, opaque target and complete owned ComboBoxCellEditorSpec; returns the owned sync result. It no longer receives &mut dyn Widget for a downcast. Default factory delegates to sync_combo_box; other trait implementations must migrate explicitly. |

These interface names/inputs/visibility and semantics are the concrete admission request; source compatibility is deliberately changed where the former self-only API could mutate a host-held peer. Exact Rust module exports and lifetimes must implement these ownership bounds, not create an alternate public contract during coding.

## 4. One bounded relation transaction within the original dispatch

1. **Host stage.** The existing router delivers the original input to the actual host under its normal complete EventContext. The host performs its existing policy/region/loading classification. A branch needing child work records exactly one CompositeEditRequest and returns its provisional handled state; it does NOT run any dependent action that requires the child's resulting value.
2. **End host scope.** Router extracts owned request and ordinary directives/invalidation, then drops the entire host EventContext and node borrow. No child lookup or borrow occurs while that Widget borrow remains. The original event stays in the outer engine call and is not dispatched again to the host.
3. **Resolve activation, qualify and execute child.** For an initial pointer entry, process only the host's ordinary prerequisite focus/Capture directives through existing engine rules before admitting delegated editing. Honor explicit release/toggle precedence and the existing already-Capture guard. Any required host lifecycle callback uses its own complete scope and ends before child access; its seed may combine with the already-selected original pointer operation in one child scope. Failed activation admits no keyboard edit. Never forward the engine-consumed entry i/Enter as phantom text. For already active keyboard editing, require current actual host Capture. Validate tree/relation mounts, current session, original domain/window and effective availability. Resolve only the sealed registered child and borrow that child alone. Construct a fresh child context: real child widget_id/geometry/animation owner/invalidation, original event/time/provenance, and DISTINCT delegated host input authority. Actual child appearance facts remain unfocused/uncaptured. ForwardCurrentInput calls the existing TextField policy/handler once. Preserve HAL-108 Allow/DeniedConsume/DeniedBubble, not a geometry-based policy bypass.
4. **End child scope.** Copy the applied canonical result, request effects and invalidation into CompositeEditReply; end context and borrow. A known synchronous result is definitive. No delayed result mailbox or next-frame semantic settlement exists.
5. **Host continuation.** Requalify and borrow only the host. Supply the owned result to the fixed private continuation. It executes the original branch's dependent actions at their actual source-defined points, including callbacks. It may return Done, or one named clear/reset operation and one final continuation. It does not invoke handle_event, borrow the child or emit another routed input.
6. **Optional second child crossing.** End host scope; requalify; execute the named clear/reset in a fresh child context; end that scope; deliver the final owned result under a new host scope. This final continuation MUST terminate. No third crossing, open-ended trampoline, queued command chain, callback-defined continuation or per-character loop is admitted.
7. **Finish original dispatch.** Aggregate ordinary host/child directives with their TRUE owners, finalize handled disposition, and finish the existing router's post-dispatch request/gesture/cursor/demand handling; do not apply an entry directive or lifecycle notification twice. Only then may routing proceed to a later original event or fallback. Pointer capture remains host-owned and Up/cancel delivery is not duplicated. Child paint/layout invalidation targets the child; host semantic visual changes target the host and required ancestors. Existing handled repaint behavior is not claimed to be a no-op optimization.

This whole bounded sequence is the CURRENT dispatch for HAL-108 section 13.5 and HAL-354 availability. A queued availability request is not newly effective halfway through the transaction. Complete the current dispatch, stop at the normal between-original-events boundary, then settle availability at its lawful cutoff. An actual immediate session retirement or invalid mount denies remaining stages. Recheck after a callback; never roll back or replay a host semantic action already emitted before a later reset failure.

### Exact per-host continuation points

| Path | Required sequence, not a common reordered callback endpoint |
|---|---|
| ComboBox ordinary text/key | Child edit and owned current result → current search/highlight/ghost work. Source combo_box.rs2088-2098. |
| ComboBox resolver commit | Fresh draft → host resolver → accepted child reset/seed → latch/popup cleanup and release request → on_committed. Rejection resets/emits nothing. Source945-1021, particularly983-1002 and1004-1016. |
| TagInput ordinary edit | Child edit → refilter/ghost, using its owned applied text. Source1886-1888 and existing key forwarding paths. |
| TagInput Enter/create/split input | Fresh snapshot/activity → host validates/toggles/creates and fires its existing on_change → child clear → final refilter. Callback-before-clear is preserved: try_create_tag612-613, Enter626-629/639-641, split1875-1877. |
| TagInput intercepted KeyDown | Child ObserveAndActivity occurs before the host's intercepted key action, preserving reset_caret_blink_on_activity1744-1746 without fabricating another event. |
| SpinBox Enter | Fresh draft → leave direct-edit mode → parse/clamp → changed-value callback then binding write → on_commit on successful parse even when value unchanged → original Capture-release request. Source429-450. No numeric meaning is delegated to child. |
| Slider Enter | Fresh draft → leave value-edit mode → parse/clamp → changed-value callback then binding write. Existing direct-edit Enter1515-1517 does not request Capture release; do not add it. Source1181-1193. |

Two value-dependent child crossings is an explicit source-path bound for ONE qualified host/child transaction, not permission for arbitrary other interactions. Ordinary old-owner retirement and new-owner activation remain distinct existing lifecycle origins, not recursive continuations or a promise that the complete external event has no other lifecycle work. Within each qualified relation, entry seed/activity may combine with the original operation; it cannot create a third crossing. Failure before a child edit or host action cannot claim either occurred. Failure after a callback reports that stage without inventing a successful clear, repeating the callback or rewriting already admitted host state.

## 5. Lifecycle and runtime property transactions

Capture entry/leave, focus loss, availability, mount retirement and explicit runtime property operations may have no original input. They use a distinct engine-only Lifecycle or OwnerProperty origin with current frame/domain/mount/session cause; never manufacture an Event or repeat provenance. Authority is ORIGIN-SPECIFIC: keyboard editing needs actual current host Capture; a lifecycle terminal uses its genuine engine cause even after Capture has ended; an owner property operation uses the explicit owning capability and its existing programmatic policy, without requiring or acquiring user Capture. A disabled/read-only or non-Capture target must not lose a previously legal programmatic property operation merely because it cannot accept user editing. The same separate-borrow/result kernel executes only the applicable closed seed/snapshot/reset/retire operations. It does not recursively route input or invoke child on_focus/on_capture_enter to pretend the child became a semantic focus owner. Child role initialization/retirement is explicit and actual host lifecycle notification occurs once. Required text-engine access is preserved under HAL-328 section 13. Presentation handles remain Update/lifetime-owned; these operations record canonical state/snap intent, not a second animation tick.

Public compatibility is explicit:

- ComboBox input_text may continue borrowing only the host's exact owned applied observation. It cannot borrow child storage.
- ComboBox set_input_text and TagInput set_items/set_policy become checked construction-only self methods; mounted child-dependent calls return OwnerContextRequired before changes. Runtime callers use the named owning context operations. This intentionally requires source/API migration; it is not a silent queue, panic fallback or claim of unchanged signature. Builders configure initial owned props without making a TextField Widget.
- Remove the self-only SpinBox force_commit route in favor of the scoped force_commit operation. Its current numeric/callback result is preserved by the synchronous host policy continuation; no private lookup or stale observation replaces the missing owner capability.
- Pure host value setters retain their existing behavior; in particular SpinBox/Slider set_value do not newly replace an active draft. Current TagInput item/policy changes that refilter must acquire a fresh owned snapshot in the owner transaction before refiltering.
- Direct external mutation of the registered internal TextField bypassing this relation is not an admitted runtime API. Child mutation methods must reject unqualified mounted-role use; public node_mut/downcast must not become a backdoor. The engineering unit must mechanically enforce this, not rely on a comment.

## 6. Construction/rebuild transaction and factory synchronization

### 6.1 Fixed composite assembly

Extend the existing WidgetTree construction owner used by create_root/add_child/true replace with one closed four-host assembly adapter. It is not Widget::on_mount tree access and not a generic child factory:

1. Install the host Box in the real tree with its actual new concrete mount and keep the composition not-ready.
2. Borrow only host to extract COMPLETE owned initial editor props/filter/presentation description; end that borrow. The host never constructs/stores the TextField Widget.
3. Engine constructs the ordinary TextField from that description and immediately installs it as the registered real child with actual tree ID/mount.
4. Under a fresh host scope bind only copied relation identity through existing Deferred wiring; record exact host/child mount association in the explicit tree-owned role state. Seal before first Layout. Only complete construction becomes ready.
5. True replacement first retires predecessor delegation/child/handles; existing preserved child lists do not confer successor authority. Preserve unrelated children and G1 registrations. Same-instance Layout lease/restore does not run assembly again.

The public tree installation methods must not return a silently incomplete live composition. Construction invariant failure is a hard construction failure under HAL-154; ordinary typed runtime/session refusal is distinct. Structural changes occur only at existing lawful construction/rebuild or Phase-2 deferred mutation, never inside an active host/child callback, Update, Layout or Paint.

### 6.2 Already-mounted cell choice sync

The actual Layout sync call must be removed from its mutation role. At the existing App deferred/pre-Update owner cut, a PRIVATE bounded collector borrows the ListView data owner only, snapshots its CURRENT registered mounted choice keys, and derives complete owned specs from current DataAdapter::read_cell, capabilities and column options. It then ends that owner borrow. Only actual Ready(String) and current visible/readable/editable/committable policy establish a string spec; Pending/Denied/Error/Missing remain explicit non-ready outcomes. Do not use the old realized-cell cache or display strings as current values.

The engine resolves each exact mounted target and invokes the new owning-context factory sync synchronously, with separate host/child scopes. Apply options, current text/reset only when required, and text-input-disabled state as one completed owner operation before the affected Update/Layout and before publishing a successful result. Preserve no-op behavior and current display/commit meaning. No &mut dyn Widget factory parameter, stale draft, best-effort drop or next-frame reply is admitted. Retired/reused row, column, target or provider revision is a typed stale/non-ready disposition, not successor rebinding. The batch is bounded by current registered roles and contains at most one current spec per role.

### 6.3 New role discovery — separate REQUIRED readiness decision

The current ListView choice pool is discovered after Layout geometry at body.rs384-397; it also adds/removes nodes at CMS1071/1106. Earlier discovery is NOT source-proven. The proposed concrete boundary is: Layout may return a PURE owned desired-choice-role manifest as output; after all Layout borrows end it is only a requested structural description. Apply its qualified current delta at the NEXT ordinary lawful Phase 2, construct complete host+child roles there, then use the ordinary single Layout of that later frame. Revalidate current provider/source and role identity; no stale manifest may install or resurrect a role. Retain one coalesced current manifest per owner, not history.

Readiness is STRICTLY ROLE-LOCAL. Until the exact structural delta for a newly discovered or reused editor role is complete, gate ONLY that role's input and publication that depend on its readiness. Do not publish that role as ready, target it through stale identity, or replay input withheld before readiness. Other ready roles, including independent roles in the same owner or manifest, continue under their ordinary contracts. An unready role MUST NEVER defer the whole scene, block unrelated widgets or input, suspend rendering, or withhold independent publication. Rejected, stale or superseded manifests cannot install or rebind the role and confer no successful installation result; their failure does not revoke unrelated readiness. Existing mounted accepted edits and their owned results remain synchronous. This is a proposed scoped readiness contract, not an implemented capability or a claim that later Layout discovery was knowable earlier. No extra Layout, phase or clock is introduced.

Current LayoutResult has no manifest result, and no complete role-local input/publication gate is source-proven. Whole-scene SceneBuildContinuation::Deferred MUST NOT implement this role-local gate. The pure manifest output and localized readiness qualification require explicit binding acceptance and later mechanical proof. Acceptance of the event kernel alone does not supply the factory/pool connection or permit a broader gate. Ordinary PropertyEditor/TreeView text/integer/float motion needs no update; their separate Layout-structural discrepancy is not silently repaired or used as permission.

## 7. Limited integration/proof boundary

Future implementation, only after complete admission, is limited to the four host adapters, one closed kernel/request/reply/continuation set, explicit WidgetTree role/session state and assembly, separate delegated context facts, TextField subordinate role, post-route owning capability, affected factory/choice collector and the readiness output/gate. No per-widget motion engine, whole CMS rewrite, generic model bus, renderer/input transport or G1 redesign.

One focused engine-owner transaction smoke must prove separate nonoverlapping host/child borrow scopes; one original event/lineage; real child geometry/owner; no fake appearance; typed policy/phase/lifetime failures; at most two crossings; actual per-path callbacks/clear order; HAL-108 pending availability boundary; same-batch text then Enter; lifecycle with no fake event; synchronous public operation/trait sync and exactly-once callbacks. Construction proof covers root/add/replace, sealed relation, recycled IDs and preserved Layout lease. Choice proof covers current Ready value vs provider non-ready states, mounted sync before Layout, manifest stale rejection and role-local readiness: while one role is unready, only its dependent input/publication is gated, and unrelated scene content, widgets, rendering, input and independent roles (including those sharing its owner/manifest) continue. Stale rejection must not rebind that role or stop independent roles. Ordinary child Update occurs once; centered P6/P7 remains excluded. Existing Timeline/G1/native evidence is not relabelled new conformance.

Nearest sources/tests: existing event_router transaction/availability owners; TextField/composite colocated tests; widget_tree mount/seal tests; src/core/app/input_value_typography_tests.rs; src/tests/renderer_z_order.rs ListView ComboBox composition and popup-isolation cases; cell factory/CMS owner tests and externally compiled public construction/runtime-operation consumers. Source read is not compilation/native proof. After a complete implementation, one proportionate focused pass and necessary build receipt precede JC visual evaluation; no broad repeated suite is authorized here.

## 8. Exact coordinated adoption candidates

These are precise candidate texts/placements only. Coordinate them with the unchanged prior architecture packet's exact section 4 redlines and earlier A–F motion constraints. No single paragraph independently activates engineering.

**HAL-101, new section 2.5 after proposed section 2.4:** “The composite editing interface, closed operation/reply/continuation set, separate borrow sequence, per-host callback positions, lifecycle/property origin, public owner context and construction/factory/readiness boundaries are exactly those in sections 3-6 of the source-bound Composite TextField engine transaction packet accepted by the governing owner. A request stages only the current original dispatch; it is not an asynchronous queue or general action bus. The engine ends the host scope before child operation and ends child scope before host continuation. At most two child crossings occur per qualified host/child transaction; the final continuation terminates. No copied host context, host handle_event replay, child appearance impersonation, delayed accepted edit/result, unqualified runtime setter, Layout installation or stale-manifest rebinding is admitted. Readiness gates only the unready role and its dependent input/publication; unrelated scene content, widgets, rendering, input and independent roles remain governed by their ordinary contracts and cannot be blocked by that gate. All existing operation/source/alignment/timing/plain/safety constraints remain. Packet activation must identify its exact accepted SHA-256; this proposed incorporation is ineffective without that attributable source binding.”

**HAL-328, add to section 13 after its lifecycle context requirements:** “HAL-101 sections 2.4-2.5 use one bounded engine-owned composite transaction. CurrentInput origin retains the original event/domain/window/time; ordinary prerequisite focus/Capture activation completes before a child operation that requires it, with remaining directives finalized after its admitted continuation sequence and no duplicate activation/notification. Lifecycle and OwnerProperty origins carry their actual cause and cannot synthesize input or require user Capture as a substitute for their own authority. Each child scope has its own real geometry/widget/animation/invalidation identity and separate engine-qualified delegated input authority; focus/keyboard/pointer requests retain the actual host owner. Actual child focus/Capture facts remain false. Required lifecycle text-engine access and exactly-once role notification remain. No nested EventRouter call, host handle_event replay or independent child tab/Capture owner is admitted.”

**HAL-108, append to sections 13.1-13.2 and 13.5 respectively:** “Composite relation/session validation is additional authority qualification, not an alternative editing-policy function. The child applies the same centralized Allow/DeniedConsume/DeniedBubble decision immediately before mutation, preserving denied document/cursor/selection.” And: “For HAL-101 section 2.5, current dispatch includes its bounded child operations and host continuations. Complete that dispatch before applying requested availability. Preserve the existing between-original-events cutoff and nonrecursive lifecycle-request rule; no later original input crosses pending policy settlement.”

**HAL-128, add a scoped composite clause after its ordinary ownership/delivery invariants:** “HAL-101 section 2.5's internal child operations are not new pointer events, gesture candidates, commits or terminals. Retain original pointer/session provenance, actual host pointer authority, text-region gating, guaranteed ordinary Up and single cancellation. Child selection geometry is real child-local geometry. No host/child stage changes winners, delivers a duplicate terminal or routes around the one arbiter.”

**HAL-151, append to its routing/ownership scope:** “HAL-101 section 2.5 executes only within the current actual interaction domain/window and its qualified tree. Every stage revalidates that scope. No default-domain fallback, foreign child/session or cross-window capture transfer is admitted; this clause does not activate deferred multi-window tree support.”

**HAL-154, append to the prior proposed fixed-role assembly clause:** “The engine completes the closed four-host assembly after host installation and before first Layout, using owned props and separate borrows; on_mount does not acquire tree authority. Root/add/true-replacement paths participate, incomplete construction cannot become live, and sealed relations cannot be lazily repaired from input or Layout. Replacing an old host retires its registered editor association before successor binding.”

**HAL-354 section 4.1, insert after the adopted availability execution paragraph:** “The narrowly admitted HAL-101 section 2.5 owner-property/factory collector and structural-manifest application execute at existing lawful App deferred/construction boundaries before affected Widget Update and appearance publication. They do not use Draft HAL-190/319 as authority or add a phase. Already accepted edits/results complete within their original transaction. Layout emits only a pure owned desired-role manifest; the next lawful Phase 2 requalifies and applies its exact current delta, and a stale or superseded manifest cannot install or rebind a role. Until that role is ready, gate ONLY its dependent input/publication; do not represent it as ready or replay input withheld before readiness. This gate MUST NOT defer the whole scene or block unrelated widgets, rendering, input or independent roles, including roles in the same owner/manifest. Their ordinary processing and publication continue. Ordinary child Update is exactly once; invalidation remains narrow and unrelated G1 publication/cutoff is unchanged.”

**HAL-026 section 10, append a scoped invalidation clause:** “HAL-101 section 2.5 child operations report child-owned text/layout/paint invalidation and host continuations report their own actual projection changes. No operation directly runs Layout/Paint. Changed geometry uses ordinary layout invalidation; a pure motion sample does not. Existing handled-event paint invalidation is not evidence of no-op clean output.”

**HAL-201/206/210/212/276:** adopt the prior ownership packet's exact coordinated replacements only with the section 3-6 engineering contract. Add to each affected owner scope: “The closed host adapter preserves this widget's current command, resolver/value/tag, callback and clear/reset order under HAL-101 section 2.5; ordinary standalone TextField Enter/Cancel shall not replace host policy. Runtime child-dependent API calls require the scoped owner context; no no-context peer replacement or silently queued sync is admitted.” For HAL-328 section 11.3, clarify the direct-edit distinction explicitly: “SpinBox numeric Up/Down stepping remains its non-direct-edit operation; an active direct text-edit session retains the existing TextField key handling. Slider's explicit value-editor Enter commits its current draft without introducing a Capture-release request; scalar Capture Enter remains otherwise governed by its existing policy.” These clarifications reconcile the inspected source branches without changing their behavior by inference.

**Shared CellEditorFactory/CMS choice bridge under HAL-101 section 2.5:** “Post-mount ComboBox factory sync takes the scoped owner context and exact target, not mutable peer Widget access. Collect current mounted-key specs at the admitted deferred owner cut from actual Ready source data and policy, then synchronously settle the complete operation before affected Update/Layout. Layout only outputs pure owned desired-role/geometry data; it does not mount/remove/sync an editor. The next lawful Phase 2 qualifies and applies the exact current desired-role delta; stale manifests cannot rebind. A newly discovered unready role gates only that role's dependent input/publication under section 6.3; it cannot block unrelated scene, widgets, rendering, input or independent roles. This is limited to the affected composite choice path and supplies no blanket Layout exception or unrelated PropertyEditor session rewrite.”

**PM coordination:** retain PM-014 verbatim and the preceding proposed PM-023 ownership record. Add this exact prevention rule to that proposed new record upon joint acceptance: “A parent context forwarded to a child, a host borrow surviving child dispatch, a result delivered at a later frame, or a callback moved across its existing clear/reset point is not a correct ownership migration. A Layout sync/installation site must not be preserved behind a renamed helper. Test the actual ordered engine transaction and ready publication, not adjacent API calls.”

HAL-002/002A require no change. HAL-079/190/319, PM-020 and unrelated Draft/Proposed text remain unchanged/inactive. No G1 authority is amended.

## 9. Exact decision requested and preservation

The closed transaction/interface and ownership direction, including scoped runtime APIs and caller migration, have Daedalus's explicit approval subject to this readiness correction. Return this corrected coordinating normative packet for exact binding acceptance: section 6.3 and the HAL-354 candidate gate ONLY the unready role and its dependent input/publication, while all unrelated scene/widgets/rendering/input and independent roles continue. Layout remains pure output, next lawful Phase 2 qualifies/applies the exact delta, and stale manifests cannot rebind. Nothing here activates law or source engineering before that acceptance; no broader readiness gate or Layout mutation may be substituted.

Source baseline: HEAD 9ef3b3d2. Full SHA-256 bindings:

| Source | SHA-256 |
|---|---|
| src/core/app.rs | 9ee5d0f6750ff5d83e5624b9ad1502f86b403114d660f8aac2b124ee309b7136 |
| src/core/widget/mod.rs | c1b509a32ab2e9f1d54488af0d18723b7c2288296458ce5b7bdef8c1ce5f62ea |
| src/core/widget_tree.rs | a08fc3c2e17bb4babfa3f020d5e375aa6feba6c31af06e8b4ffd08b4ec8bb9e2 |
| src/core/event_router.rs | 7729a7dd55118270c0fdc49137046f7b80be9ed04630a31471477c191b957115 |
| src/widgets/text_field.rs | dea11f91fab97dd8ba0903978f41370710a8da0c7f16aba8f4169adf4d13b3c3 |
| src/widgets/combo_box.rs | 6c4261b6eaa719e85a415cb23c298901eca02ad33431526bc664295fee68cef1 |
| src/widgets/spin_box.rs | 44a47afdaeed0fbb912a6298dafd6804f0876e6ecf94d432dca15272b562e3fa |
| src/widgets/slider.rs | 055df006f7b3e23d31b02b053bd54fbdca8bd95418fc9624191b0d1e9aff4b73 |
| src/widgets/tag_input.rs | 952fc905f6fc1cb1f330a2b528f30d6e69bfce0edf174a5a2860328cf06695f6 |
| src/engines/cell_mechanics/mod.rs | 72acf92e89904ab6d806e6d5a6be0eda930da03e530a370991fe2bec0cfc6234 |
| src/engines/cell_source/mod.rs | 74ff2b2037811b91f3f3ccf709a7f33645000db7144b8041c41ca6f9f89ec0a1 |
| src/widgets/cell_editor_factory.rs | 34d56289a9813adc62b8d6b250edf282525b3eb6bb42d44dcc9724b58a39a6aa |
| src/widgets/list_view/core.rs | f6ec93720b1d61ab2f1c3b6962e08d38837ee3a75cecbc750fe01467fe130653 |
| src/widgets/list_view/body.rs | eed0c98f5aa6adc01fa3612d9ffefe758afb7aec355fea1673bc91030148f229 |
| src/widgets/tabular_view/data_adapter.rs | 6543165a4dfd87325a3f34640d3ffc18be150fb2833b171b3d6fbf7ced5c48a4 |

This correction modifies only this existing inactive document. Prior proposals, governing documents, runtime/G1/Appearance/PM state and all tests/examples are unchanged. No compilation, test, native, commit or push result is produced. Documentary correction does not establish executable feasibility or native acceptance; exact corrected binding acceptance remains pending.
