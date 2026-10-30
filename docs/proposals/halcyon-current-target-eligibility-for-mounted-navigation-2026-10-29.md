# Current native-target eligibility for mounted navigation

**PROPOSED / INACTIVE / NOT BINDING**
**Date:** 2026-10-29.
**Task:** HAL-TARGET-ELIGIBILITY-OWNER-CONTRACT-PROPOSAL-01.
**Author:** JC requirements; exact documentary candidate prepared by Halcyon Actual under the issuing task.
**Issuing Daedalus:** .
**Separate Halcyon supervisory Daedalus:** .
**Actual:** .
**Final owner and veto:** JC.
**Baseline:** master 9ef3b3d2ff5f48048bb32763eda34670bb52831c, Halcyon 0.227.9-beta.

This is one inactive subordinate contract packet. Every proposed MUST below is candidate text, not current law or implemented capability. No accepted SPEC is edited, no API or dispatch/storage topology is chosen, and no native proof is asserted. Independent Halcyon owner acceptance and separately attributable engineering admission remain required. Viora supplies a real consumer requirement, not Halcyon architecture authority.

The earlier proposal at docs/proposals/halcyon-current-target-eligibility-before-update-2026-10-29.md remains unchanged, SHA-256 c276f8df631c721ff582944aee8527f7b40345d2495709451c735b87fe354a19. This requested draft neither adopts nor rewrites it. The guarantee here is precisely about actually admitted current native-target state before the next affected Update; it does not pretend to predict arbitrary future Layout.

## Pre-Flight

- Objective: provide exact inactive owner-scoped clauses for current native-target eligibility/loss reaching an actually associated mounted navigation consumer before its next affected canonical timed Update.
- Governing material reviewed: HAL-002/002A, active HAL-081B/128/151/328/354/355/356, applicable HAL-266A/357 and adopted HAL-309. App, WidgetTree, UpdateContext, EventRouter, UI-scale and native-fixture sources were verified.
- Governing authority and status: 002 Foundational, 002A Permanent, 081B CLOSED/Fully Implemented, 128/151 Implemented, 328/354 Binding, 266A/355/356/357 adopted in their declared scopes; 309 Adopted. Draft 018/190 and Proposed 363/364 remain inactive.
- Authority change: NONE. Only insertion candidates inside this inactive file are produced.
- Target layer and existing state: canonical native App, one retained tree/Update, renderer-owned target metrics and existing routed capture lifecycle. Baseline has no tracked changes and only the protected earlier untracked proposal.
- Owned file: create exactly docs/proposals/halcyon-current-target-eligibility-for-mounted-navigation-2026-10-29.md. All existing files, including the earlier proposal, remain protected.
- Named invariants: engine sovereignty, exact target/mount/lifetime association, single canonical timed Update, no peer references, no read-phase semantic mutation, capture lifetime, historical-versus-current truth, no stale resume.
- Forbidden behavior: private renderer/tree access by consumers, mock native FusedResize, primary Absolute-only watch repurposed for secondary look, OS semantic authority, hidden global registry, new tick/phase/router, paused-time motion accumulation, 2D contamination or Viora state in Halcyon.
- Existing mechanisms and reuse: current native target allocation/admission, public owned status/geometry, existing capture teardown, mount lineage, single Update/G1 cutoff and target preparation inspected. The early PUBLIC join is absent on these inspected canonical surfaces; no replacement owner is proposed.
- External boundary: Viora owns physical validation, Walk/Scene semantics and G2. Its reported test results are not re-certified here; no Viora source is accessed or modified.
- Test ownership: existing native App/public G1 fixture, retained frame, custom-render, gesture-cancellation and navigation owners. Future proof is defined below, not executed.
- Exact documentary verification: Grip commands ws halcyon; read docs/proposals/halcyon-current-target-eligibility-for-mounted-navigation-2026-10-29.md max-lines 700; read docs/proposals/halcyon-current-target-eligibility-for-mounted-navigation-2026-10-29.md hash; git diff; git status; protected-source hash rebind.
- Completeness boundary: exact proposed normative insertions, current public/source gap, conceptual outcomes, owner/phase crosswalk, native oracles and review blockers. No feature implementation.
- SemVer/changelog: N/A; runtime and public API remain unchanged.
- Git/destructive/external effects: no staging, commit, push, deletion, release or external system mutation. Task-authorized report delivery only.
- Out of scope: source/test/native execution, accepted SPEC amendment, widget/appearance/Showcase/TextField/PM/Viora edits, generic event bus and renderer redesign.

## Halcyon Pre-Flight

- Governing read status: source-bound owners above; 002/002A remain supreme.
- Widget policy: no existing policy changed. Candidate applies only to admitted mounted 3D navigation participation with an actual target association.
- Interaction added: none active; fresh entry remains under accepted routed interaction policy.
- Applicable FORBIDs: no OS authority bleed, peer ownership, read-phase mutation, hidden input state, second timing authority or stale mount/capture resurrection.
- Existing framework inspected: native coalesced resize/admitted geometry, public Screen hooks, scoped own geometry/status, UpdateContext, G1 and canonical capture cleanup.
- Reinvention risk: no new target registry, semantic bus, renderer, timer or consumer-specific engine path is admitted.
- Demo compliance: no demo or Escape handling changes.

## 1. Source qualification

**Current finding:** no complete PUBLIC retained canonical route was established for the required current native-target loss before the next affected navigation Update. This is bounded to inspected owners and does not deny that conditional callbacks exist.

| Source/API | Current behavior and timing | Why insufficient |
|---|---|---|
| app.rs:19394–19427;16759–16814 | Native Resized is coalesced; App applies private physical size, renderer/compositor bounds and root allocation before routing. | No generic mounted-navigation target terminal is delivered there. Raw OS observation is distinct from admitted state. |
| app.rs:17570;17662–17668 | Screen post-route flush runs before base-zero public UI-scale Inactive publication. | The flush can still read the preceding positive status. |
| Screen::update at app.rs:8423/9223, called at17880 | Later retained Screen update exists after zero publication. | It receives only mutable WidgetTree, not current App target facts. Conditional build/signal callbacks do not supply an unconditional retained lifecycle join. |
| AppContext::ui_scale_status at app.rs:7869;ui_scale.rs:83–113/196–213 | Genuine PUBLIC owned Copy status has physical metrics/revisions and output state. | Same-density positive restore refreshes effective target metrics at18532–18538 after Update/Layout; previous Inactive can remain visible earlier. Output accounting is not input authority. |
| EventContext::widget_global_rect at widget/mod.rs:2342–2350;tree:2497–2499 | Genuine PUBLIC scoped own-ID getter copies stored absolute_paint_rect. | Pre-route projection app.rs:4254–4293/16840–16851 still derives dimensions from existing layout rects; no current native target/frame qualification. |
| UpdateContext at widget/mod.rs:2461–2756 | Public theme/appearance/animation/G1 publication; own_presentation_geometry:2542 is crate-private. | No public current native-target activity or extent. Window/domain active appearance facts are not positive-target facts. |
| app.rs:2981–2999/1541–1544;3094 | Timed Widget Update precedes actual Layout. | A later zero layout, preparation or paint callback cannot prevent an already-completed step. |
| window.rs:380–390;app.rs:19315–19364;router.rs:6831–6835 | Native converter emits HalcyonEvent::Window resize; conversion intake processes RawInput; FusedResize arm does no widget route/cancellation. | The comment expecting Screen resize handling is not a canonical native caller. |
| HAL-128:524–531/574–593;app.rs:2557–2630 | Qualified geometry retirement protects static primary Drag/Absolute. | It is neither secondary look admission nor a public timed-consumer channel. |
| app.rs:6476–6513 | Real focus loss cancels pointer sessions, releases keyboard Capture and clears focus. | Zero native extent is not guaranteed to produce that independent lifecycle. |
| app.rs:18446–18459/3264–3272;tree:1377–1419 | Whole inactive native extent omits the preparation snapshot; otherwise final metrics follow Layout. | Old prepared status may remain historical. Preparation owns no navigation cancellation. |

The engine already owns both sides: App/renderer target truth and EventRouter/WidgetTree participation/lifecycle. The missing capability is the early qualified PUBLIC connection, not a missing camera, physics solver or renderer. There is no demonstrated need to amend the Constitution.

### 1.1 Temporal scope

A zero superseded by a positive size before the existing coalescing owner admits it is not an admitted zero interval. Conversely, an actual zero/inactive/unavailable admission before a consumer Update must protect that very next affected Update, even without a focus event or another key/pointer event.

If loss is first admitted after a consumer already completed Update, the required terminal precedes its next affected Update; the engine must not claim it prevented the past step. A local region collapse first established by later Layout is not interchangeable with a pre-Update native-target admission. Current causal geometry records can identify an invalidated basis, not arbitrary future rectangles. No predictive future-layout guarantee or same-traversal reorder is silently selected here.

## 2. Exact inactive insertion candidates

Only the paragraphs inside the following candidate bodies are proposed for future coordinated integration. Placement instructions are editorial, not normative. All pre-existing accepted text, including unrelated Proposed markers, remains unchanged.

### A. HAL-354 §4.1 — early participation guarantee

**Exact placement:** after the complete mounted immutable Update-publication subsection ending “bus, arbitrary cross-widget mutation or application-domain authority.” (current line493), before the existing Proposed363/364 paragraph.

**Candidate body:**

**INV-354-NAV-TARGET-OWNER / FORBID-354-NAV-TARGET-INFERENCE.** The canonical App/WidgetTree owner MUST qualify target-dependent mounted 3D navigation participation against an actual explicitly associated engine target. Qualification MUST preserve the App/tree lifetime, exact consumer mount, exact associated view/target mount where applicable, owning window/interaction domain, native target identity, and current engine admission/frame basis. A recycled NodeId, surviving TreeWidgetId after concrete replacement, sibling/active-viewport inference, previous positive dimensions, compositor scene_key or G1/renderer result MUST NOT substitute for that association. No consumer gains a peer-widget, WidgetTree, private AppContext or renderer capability.

**INV-354-NAV-TARGET-PREUPDATE / FORBID-354-NAV-TARGET-LATE-LOSS.** When the canonical engine admits that associated native target as zero-sized, inactive or unavailable, an attributable current eligibility or termination fact MUST be effective at the mounted consumer's PUBLIC participation/lifecycle boundary before its next affected canonical timed Widget::update may apply any further held navigation or look delta. Already admitted loss MUST also prevent later affected routed navigation input from renewing the revoked eligibility. The original target/mount/lifetime and actual cause MUST remain distinguishable. A fact that the consumer cannot lawfully observe in time, a previous completed frame, or a cancellation after that Update does not satisfy this guarantee. This contract selects neither a Rust API nor notification/storage topology.

**INV-354-NAV-TARGET-ONE-UPDATE / FORBID-354-NAV-TARGET-SECOND-CLOCK.** The guarantee MUST be completed under existing engine event/deferred/Update ownership, without changing the canonical phase order, running a second Widget Update, adding a tick/router/scheduler, granting Layout/Paint/preparation semantic mutation, or suppressing unrelated widget work. Ineligible elapsed time MUST NOT be retained as motion debt or replayed on restoration. The engine clock and ordinary supplied dt remain the timing authority; no consumer timer or forged dt is admitted.

**INV-354-NAV-TARGET-OUTCOME / FORBID-354-NAV-TARGET-AMBIGUITY.** Public qualification/refusal/termination MUST distinguish the actual meanings of Eligible, Ineligible, Denied, Stale and Retired defined by this coordinated contract. These are conceptual meanings, not public Rust spellings. No stale or unavailable evidence grants eligibility. Known zero/inactive/unavailable admission MUST NOT be hidden as an indeterminate successful participation. A refused new participation attempt MUST NOT modify a different owner's lawful authority. Input qualification is not a new use of the G1 complete-request/result channel as a general event bus.

### B. HAL-355 §10.2 — authoritative target fact and stage distinction

**Exact placement:** after the complete existing target sizing/activity paragraph ending “invalidates incompatible targets and fronts before paint can sample them.” (current line1107), before §10.3.

**Candidate body:**

**INV-355-NAV-TARGET-TRUTH / FORBID-355-NAV-TARGET-SEMANTIC-RENDERER.** The HAL-354 mounted-navigation pre-Update guarantee MUST derive its mechanical native-target fact from the canonical engine's actually admitted target identity, extent and lifecycle, preserving renderer-owned sizing/configuration and existing HAL-266A final metrics. Raw OS resize intent, base-surface presence, guessed DPR, old logical layout, UI-scale output status and a last-good front MUST NOT establish current navigation eligibility. Coalesced observations not admitted as a target transition MUST NOT be reported as an admitted zero/loss interval.

**INV-355-NAV-TARGET-STAGES / FORBID-355-NAV-TARGET-FALSE-RETIREMENT.** A still-registered zero or inactive target is ineligible, not automatically a Retired lifetime. Native target unavailability, permanent target retirement, widget removal, request failure, compatible FailedWithLastGood, G1 transfer settlement, committed tuple and display MUST retain their distinct meanings. Target recovery may restore mechanical resources and presentation without restoring navigation authority or relabeling an old view as a new semantic request. Preparation, GPU and compositor owners MUST NOT clear application held keys, invoke navigation semantics or repair a missed pre-Update guarantee.

### C. HAL-356 §6.3 — navigation transient-state obligation

**Exact placement:** after the existing paragraph ending “A later frame cannot continue motion from a stale key or gesture.” (current line315), before the existing mode/projection-change paragraph.

**Candidate body:**

**INV-356-NAV-TARGET-LOSS / FORBID-356-NAV-TARGET-HELD-RESUME.** An admitted mounted navigation consumer whose associated target loses current eligibility under HAL-354 MUST clear its complete transient held-navigation, retained velocity, look/pointer operation and pending entry before the next affected timed Update can move or rotate the camera. It MUST NOT publish navigation changes derived from the revoked held state. This clears transient input authority only; committed application/domain values, collision semantics and independent model/Scene state are not reset. Target facts and consumer semantic/representation validity remain separately qualified.

**INV-356-NAV-TARGET-REENTRY / FORBID-356-NAV-TARGET-AUTO-REENTRY.** Positive target restoration, a compatible front, old pending entry, repeated key, historical G1 result or restored focus MUST NOT renew held keys, Capture or look. Later participation requires current target qualification and fresh routed eligible input under the existing accepted interaction policy; when Capture is required, the actual current mount's engine Capture-entry acknowledgement remains mandatory. This creates no new binding, changes no legitimate fresh policy-specific entry action, and grants no focus-only navigation authority.

### D. HAL-128 §6 — pointer/gesture/cursor termination ownership

**Exact placement:** after the complete existing INV-PC5 paragraph ending “No layout invalidation or broad repaint is authorized by pointer cancellation.” (current line264), before “Geometry-dependent Absolute cancellation”.

**Candidate body:**

**INV-128-NAV-TARGET-TERMINAL / FORBID-128-NAV-TARGET-CAPTURE-LEAK.** For explicitly admitted HAL-354 target-dependent mounted navigation, current target-loss settlement MUST use the existing exact-owner pointer/gesture cancellation and cursor-lease machinery. It MUST revoke affected pointer authority and restore only its owner's hidden-cursor lease, notify only live current owners through lawful lifecycle callbacks, preserve idempotence and narrow retained invalidation, and prevent queued stale gesture work from reviving that operation. Pointer termination alone MUST NOT be treated as keyboard Capture release. This is a separate target-dependent contract; it does not widen HAL-128 §14's primary Drag/Absolute profile or authorize using that watcher for secondary look. No unrelated capture, focus, committed value or gesture policy is changed.

### E. HAL-328 §3 — scoped keyboard termination, including suspended authority

**Exact placement:** add §3.11 immediately after the complete existing §3.10 and before §4 (current lines441–447).

**Candidate body:**

### 3.11 Target-dependent mounted navigation loss

**INV-328-NAV-TARGET-RELEASE / FORBID-328-NAV-TARGET-KEYBOARD-LEAK.** Actual eligibility loss of an explicitly admitted HAL-354 mounted navigation owner MUST settle its affected keyboard Capture through the existing framework release/lifecycle owner before the next affected timed Update. The live consumer receives lawful teardown sufficient for HAL-356 transient-input cleanup; a destroyed or replaced old widget MUST NOT be invoked. Pointer cancellation and keyboard Capture remain distinct. Semantic focus and unrelated authorities are preserved except where their existing independent lifecycle requires otherwise.

**INV-328-NAV-TARGET-NO-RESTORE / FORBID-328-NAV-TARGET-SUSPENDED-RESURRECTION.** For this admitted navigation profile only, §3.10 overlay resumption requires that no intervening target-loss terminal revoked the underlying navigation authority. Overlay dismissal, positive resize or focus memory MUST NOT restore target-revoked Capture or pending entry, even if a numeric widget ID still exists. The framework owns that suspension/termination bookkeeping; the consumer MUST NOT mirror or mutate it. Ordinary text-editing overlay suspension and every unrelated interaction policy remain unchanged. Fresh Capture follows the already accepted entry policy and actual entry acknowledgement.

### No insertion into HAL-081B or HAL-151

HAL-081B remains closed and unchanged. This packet references its existing renderer configuration, target acquisition and compositor limits; it neither reopens that area nor authorizes release registry introspection, duplicated configuration state, compositor hit testing or a surface-aware SceneGraph.

HAL-151 remains the existing window/domain focus-loss and isolation authority. Native target loss is not a fabricated FocusChanged or window deactivation. Its real focus/unmount/window teardown continues to apply independently. No per-window widget-tree expansion or cross-window capture is proposed.

## 3. Conceptual outcomes and lifetime

These definitions accompany candidate A; they are not an enum, error schema, durable mailbox or API design.

| Meaning | Exact contract result |
|---|---|
| Eligible | Current exact target association and admitted engine facts permit participation under the separate existing input/Capture policy. It grants neither Capture by itself nor GPU/semantic validity. Stable legitimate participation need not be re-entered every frame absent an actual loss. |
| Ineligible | A known current associated target zero/inactive/unavailable condition forbids navigation participation. Its actual reason/identity is retained; transient eligibility is revoked before the next affected Update. |
| Denied | The requested participation was not lawfully admitted. It confers no target or input authority and cannot replace another owner's valid participation. An independently occurring loss still requires termination. |
| Stale | Previously supplied association or evidence no longer qualifies the current target/consumer/mount/admission basis. Equal dimensions or IDs cannot make it current; it cannot be applied to a successor. |
| Retired | The named source/target/association lifetime ended. Which lifetime ended and its original identity remain attributable. Dead mounts receive no callback or resurrected permission. |

A current fact or termination MUST be source-qualified at use; observation of historical values is not continuing permission. If current qualification cannot be established, participation cannot be represented as Eligible. The contract requires no persistent result mailbox, global registry or unbounded history. Exact bounded representation and retirement mechanics belong to later engineering admission.

## 4. Owner and phase crosswalk

| Clause/phase | Existing owner | Required candidate boundary |
|---|---|---|
| Native ingress | OS transport → canonical App intake | Observe/coalesce without granting semantics. |
| Target admission/extent | Renderer/App under HAL-081B/355 | Establish actual engine target fact; retain existing configuration/acquisition owners. |
| Mounted relation/currentness | WidgetTree + App under HAL-002/354 | Qualify exact consumer/target concrete mounts and lifetimes; no peer references or inferred relation. |
| Before affected routed input and next timed Update | App/WidgetTree under HAL-354 | Make actual admitted loss effective publicly and prevent one further held/look step. A later callback is too late for an already affected Update. |
| Pointer/gesture/cursor cleanup | EventRouter under HAL-128 | Exact live-owner cancellation; no keyboard-release inference. |
| Keyboard cleanup | EventRouter under HAL-328; HAL-151 independently on real window loss | Release affected Capture and prevent suspended authority resurrection, preserving unrelated focus/state. |
| Transient camera/input state | Mounted consumer under HAL-356 | Clear held/velocity/look/pending entry, not committed domain state. |
| Ordinary timed Update / G1 cutoff | Existing App/WidgetTree under HAL-354 | One dt traversal and original post-traversal transfer cut; G1 result is not eligibility. |
| Layout → final metrics → Paint/GPU | Existing Layout/HAL-266A/355 owners | Immutable consumption and mechanical target work; no late semantic input repair. |
| Restoration | Existing routed entry owner under HAL-328/356 | Current positive target plus fresh eligible input/actual Capture acknowledgement, without old held-state reuse. |

The required engine-level generalization is justified by two actual existing owner obligations: HAL-356 already supports retained routed held-key navigation, and Viora is an independently owned real consumer that needs the same engine-native loss timing. Their common need is mechanical participation/lifecycle, not Walk physics. This warrants only the explicitly scoped target-dependent boundary; it does not justify a universal widget bus, generic model transport or fictional consumer family.

## 5. Constitutional and adopted-owner consistency

| Authority | Preservation / exact new subordinate scope |
|---|---|
| HAL-002/002A | Single retained owner, stable qualified IDs, ephemeral borrows, engine sovereignty and phase separation retained. No cross-widget references, async UI mutation, hidden global or read-phase domain write. No constitutional amendment was shown necessary. |
| HAL-081B | CLOSED rules retained. No registry/configuration duplication or compositor input authority. Any future implementation requiring a change there must stop for explicit reopening, not infer it from this packet. |
| HAL-128 | Existing pointer teardown remains owner; candidate D is a new explicit scoped trigger, not a reinterpretation of primary Absolute geometry law. |
| HAL-151 | Actual focus/window loss remains independent; zero size is not focus loss. Current primary-owned widget-tree limitation remains. |
| HAL-328 | Candidate E adds an explicit navigation-only target terminal and narrow no-resume condition for suspended authority; existing entry/Escape/focus/text-editing laws remain. This is proposed new law, not a claim that current §3.10 already provides it. |
| HAL-354 | Candidate A supplies the missing early owner contract; no second traversal and no generalization of G1 into a bus. |
| HAL-355/266A | Target facts and final render metrics retain ownership; eligibility is separate from preparation/front/display. No renderer-side navigation semantics. |
| HAL-356 | Candidate C adds target-loss transient cleanup while retaining camera-only state, existing dt and actual Capture acknowledgement. |
| HAL-357 | Domain composition and committed associations supply neither mounted input identity nor consumer semantics; flat navigation needs no synthetic domain. |
| Viora/Halcyon boundary | Viora's exact-source collision/Walk/Scene/G2 remain outside Halcyon; consumer tests and requirement do not create engine adoption. |

No accepted authority was found that forbids the owner-qualified early guarantee as scoped. Code feasibility, public representation, native proof and the narrow new HAL-328 condition still require explicit review/admission. The packet does not authorize modifying any governing file.

## 6. Minimal future integration and native oracles — UNEXECUTED

Use canonical App::run and an external public mounted navigation consumer with its actual associated ordinary 3D target. A manual private helper call, a mock resize/cancellation or a positive-only G1 test cannot substitute. Record original consumer/target/mount/window/frame identity, actual target admission, real timed dt, lifecycle order, held/look state and semantic navigation delta.

| Case | Required proof |
|---|---|
| Positive baseline | Actual positive native target and fresh lawful Capture/input permit existing navigation; ordinary request/preparation behavior remains. |
| Positive → admitted zero | With keys/look held, real native admission precedes PUBLIC current loss/termination and complete transient cleanup, all before the next affected timed callback applies a delta. No extra movement, rotation or stale-input view revision. No independent focus event/key-up/pointer-up is assumed. |
| Admitted inactive/unavailable | Preserve exact cause and perform the same early protection; request rejection with compatible last-good must not be mislabeled target retirement/unavailability. |
| Coalesced zero → positive before admission | Trace actual admitted positive state; do not fabricate a zero interval or terminal from raw OS resize alone. |
| Positive restoration after real loss | Mechanical target/output may recover, but old held keys, look, pending entry and suspended Capture do not resume. |
| Fresh eligible input | Existing legitimate entry policy and actual current-mount acknowledgement admit later input; only fresh eligible input drives subsequent navigation. |
| Denied/stale/retired | Observe original identity/cause, no successor callback or authority transfer, no mutation of another consumer. Include concrete replacement at the same TreeWidgetId, unmount and target withdrawal. |
| Overlay/focus/cursor | Target loss while navigation Capture is suspended cannot resume on dismissal; real focus loss remains terminal; hidden cursor cannot outlive its owner. Ordinary text-editor suspension remains unchanged. |
| Currentness versus later Layout | Loss first admitted before Update protects that Update; loss first established later protects the next affected Update, without retroactive success claim, guessed future rect, second pass or read-phase cancellation. |
| Isolation/no-use | Unassociated 2D clients, ordinary controls and primary-drag routing retain behavior; no 3D work in SceneGraph/Batcher/DrawPlan/SceneCache/RenderGraph and no idle eligibility polling/new Timeline demand. |

Nearest existing owners: src/core/app.rs retained/native ordering; src/tests/retained_value_updates.rs; src/tests/custom_render_preparation.rs:433; tests/gesture_cancellation_stage4.rs; tests/three_d_navigation.rs:740; tests/app_frame_realization_native.rs:774–1252. Existing unit cleanup/post-layout metrics and G1 positive changed/equal claims are narrower than this matrix.

No implementation/test/build/native process ran for this documentary task. Native G1 remains separately UNPROVEN at the reported Grip exec-build activation blocker. If a permitted native environment cannot produce an actual admitted zero extent, that zero oracle remains UNEXECUTED; an inactive substitute must retain its actual classification.

## 7. Source bindings and preservation


All SHA-256 values below bind the inspected baseline, not future implementation.

| File | SHA-256 |
|---|---|
| AGENTS.md | 66d3a0842f60bf12b34382b20b877a19dfa778e0a2dac972d3c126e3ad6f13a5 |
| PRE-FLIGHT.md | 12f1bfecccbac7170a88aaa2d55a5c176686d251b40d25bdeb97258b86087636 |
| docs/ENGINEERING.md | 24e9edcccf85d2b0db2f4dac905c943fc234fd217df691e981814c391906b624 |
| PROJECT-ENTRY.md | 1491b06f1fb510ac32663960f154d50d1fdd57d8e98d5be60310052f24cc7e39 |
| SPEC-HAL-002 | 8b1c3f3217ecfffb7b06502dce17e70984887f403afba59d023bacfed56f46db |
| SPEC-HAL-002A | f6ab1927a311c5945bc224860d642834d4edde5c3371ead6a0576d8ffb05cc56 |
| SPEC-HAL-128 | 3b99b067113ad63c9e8c00d60fc253c9617ffb62a1680f6bc6745def7b902bcb |
| SPEC-HAL-151 | 6a4edd8ed102d326c3ebd24d6a0103cba42cd3dd349cb1f1ea43a141530a9ae8 |
| SPEC-HAL-266A | d9cf0098ad19a2338acb562187ecb079cc0051f3aa2c83c5894ccc7f6ede6232 |
| SPEC-HAL-309 | 883eabdce15a3b6d145a2de788bcb223a0a86e6c784f7ff8497c93d4ac599fc6 |
| SPEC-HAL-328 | 81ee5ab37cfb94561941e90ac9f0ccc071f8d100aeab8a21decd8e2924005027 |
| SPEC-HAL-354 | a142760ba2e9ac44650735101559b1e2ad63513c541388225143c6634a0d8cfe |
| SPEC-HAL-355 | edc1bcb236f9ce104d79841ba2649767e0067aa0d1bc6a979b2c3cabbe6ed585 |
| SPEC-HAL-356 | b0590eba45de02ba5933f7c97766bd4ebe0702e476fd917469f52fd78dfa4fff |
| SPEC-HAL-357 | 2288f2c325c6f4a145a694420ea6d583afdce91ad8184a45787ee9a3bccd451c |
| src/core/app.rs | 9ee5d0f6750ff5d83e5624b9ad1502f86b403114d660f8aac2b124ee309b7136 |
| src/core/widget/mod.rs | c1b509a32ab2e9f1d54488af0d18723b7c2288296458ce5b7bdef8c1ce5f62ea |
| src/core/widget_tree.rs | a08fc3c2e17bb4babfa3f020d5e375aa6feba6c31af06e8b4ffd08b4ec8bb9e2 |
| src/core/event_router.rs | 7729a7dd55118270c0fdc49137046f7b80be9ed04630a31471477c191b957115 |
| src/core/app/ui_scale.rs | ea7130822a19313f2e965795f67ee3a1ab548c1c2e9b13b078b03a43a7957cfa |
| src/platform/window.rs | ac2e8b0f6021da8cb220540de6f22f7c0cfb63134783d7c164496dd1656a12ef |
| src/renderer/wgpu_renderer.rs | 48a853ebdd21cd1c044f27dbf01282df0f31a14e14f15d5055bbbf192deff8c3 |
| src/three_d/viewport.rs | 39621fff482c963d9555654b2ecee9da1fec6b240de8a56ae036ebb83fd5aa6a |
| tests/app_frame_realization_native.rs | 5737eaf55cd499bed8def0aa544c44977edfe6dc7f0fea97d90e8bc3d8149a4f |
| SPEC-HAL-081B | f6b02a9f1f794ecdc592b71b978ec1a8b08a5fd3abd37579c3bf2ba1ec4bc324 |
| Earlier protected proposal | c276f8df631c721ff582944aee8527f7b40345d2495709451c735b87fe354a19 |

The table binds the independently inspected baseline, not future code. No accepted source/status is advanced. Exactly this newly requested document is owned; the earlier untracked proposal and all tracked files must remain byte-exact.

## 8. Review and next boundary

Send this complete exact candidate and source/preservation evidence to issuing Daedalus, explicitly identifying separate Halcyon supervisor . Issuing-consumer review is not Halcyon adoption; JC retains final veto.

Proposed next step is independent Halcyon owner disposition of candidates A–E and their scope. Only after exact coordinated normative acceptance may a separately authored engineering admission choose the public representation, authentication, bounded lifetime and proof unit. No executor may infer that permission from this file. No source feature, test job, SPEC insertion, native launch, commit or push follows automatically.

