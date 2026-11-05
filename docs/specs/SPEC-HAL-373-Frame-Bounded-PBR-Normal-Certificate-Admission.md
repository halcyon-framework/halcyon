# SPEC-HAL-373: Frame-Bounded PBR Normal Certificate Admission

**Status:** DRAFT / INACTIVE / NOT BINDING\
**Authority classification:** corrected draft-intent; no adopted extension\
**Implementation classification:** CPU-only worker proof/finalization protocol and public completion wake absent; synchronous verifier implemented\
**Date / same-unit correction:** 2026-11-05\
**Current decision source:** PRIMARY Daedalus's `HAL-373-SAME-UNIT-ARCHITECTURAL-CORRECTION-AFTER-EIDOS-CPU-OWNER-AUDIT-01`, under JC's native Inspector responsiveness objective\
**Supervising technical owner:** Daedalus, \
**Executor:** Halcyon Actual, \
**Current selected design:** one specialized Fabiana-owned CPU preparation worker; HAL-owned pure proof and guarded UI/Context finalization; canonical HAL completion wake\
**Inspected runtime revision:** `2f3cf00a69e8800e78917679ebb5d872c11ccdba`, Halcyon `0.230.3-beta`

The filename/title are retained as historical identity. **UI-frame iteration of the entire normal proof and the initial prohibition on an OS CPU worker are SUPERSEDED.** The selected correction executes long CPU preparation/proof off the UI thread. Update/flush may consume and install a READY immutable result; they must not perform the long proof. No second competing HAL373 is created.

This remains a review candidate, not implementation permission. MUST/SHALL below describe the proposed contract upon separate adoption. The concrete owner split and capacities are selected; exact public interfaces, CPU input/proof-token representation, cancellation bounds, wake/lifecycle interface and short finalization proof remain OPEN in [section 10](#10-open-technical-decision-register). Recording this correction changes no accepted R024/R028/HAL355/002 law.

## Pre-Flight

- **Objective:** remove original HAC CPU preparation and full normal certification from the synchronous native model-selection UI path while preserving exact verification and admission.
- **Standing objective:** usable Fabiana Inspector with responsive mouse/key/scroll/focus/selection and a truthful old compatible complete PBR front until a fully admitted successor is ready. No semantic, material, source, lighting or UI redesign.
- **Role/continuation:** Daedalus selects architecture and reviews the engineering contract; Actual records current source and this same-unit correction only. JC retains product/constitutional control. Return the reconciled inactive draft before a separately authorized implementation.
- **Authority:** current materialized Work Doctrine and PROJECT-ENTRY; supreme HAL002/002A, adopted HAL309, binding HAL355/R024/R027/R028/HAL370, HAL042/HAL354 and HAL021's existing time ownership. Reuse unchanged complete reads; inspect newly affected CPU input, worker and wake owners. Eidos is read-only comparison evidence, not Halcyon law or an adopted subsystem.
- **Owned artifact:** this existing file only. No runtime, tests, other SPEC/index/guide, manifest, scripts, assets, Fabiana/Eidos, task graph or source correction is modified. Existing foreign R024/R028/HAL370/proposal work remains protected.
- **Reuse:** same HAL authoritative normal proof and controlled registration, current App native wake/event loop and lawful UI phase, existing Context/Device/Queue/target/front custody. One specialized FAB worker supplies independent CPU ownership; no general orchestration crate/framework, second verifier or Context.
- **Prohibitions:** no Context/Device/Queue/GPU/resource leases/semantic Scene on the CPU worker; no trusted app Boolean or SHA-only acceptance; no source repair, skipped proof, partial admission, UI proof loop, polling-only Screen update, direct consumer winit, fake SignalBus sender, ENV/cfg/feature gate or extra clock.
- **Verification:** source/document readback, links/headings, supersession consistency, owned diff and identified protected beforeimages. Future tests in section 9 are NOT executed here. No expensive admission, build/test, timing, GPU/native/GUI or asset workload.
- **Release/history:** inactive documentation correction only, SemVer/changelog N/A. One scoped local documentation commit; preserve the initial draft commit as provenance, with no push or history rewrite.

### Halcyon Pre-Flight

- Existing binding source/identity/phase/resource and profile rules remain exact. A CPU proof result is not a live Context admission or display result.
- No widget policy or interaction is added. Selection intent, focused Enter, pointer capture, SplitPane behavior and ordinary user input remain their current owners.
- HAL021 is not a CPU task scheduler. The new selected OS worker is specialized FAB-owned CPU preparation, not a HAL Timeline, renderer worker, background GPU owner or generic async engine.
- Existing `needs_update` may serve lawful bounded UI result consumption when actually required, but cannot substitute for completion wake or run the full proof. No mandatory busy polling or per-cell repaint.
- HAL372 remains Draft/Inactive with every source-group and coverage/depth/shadow decision open. Current `WheelSurface`/`Viewport3D` has no implemented 3D hover/outline primitive; this task adds none. HAL371/focus work, FAB018 semantic drafting and the original eight TRS refusals are separate.

## 1. Incident, correction and scope

The task supplies **3498.579 ms** in `register_prepared_asset_total`/normal certification on real native model selection, through `Screen::flush_pending_actions -> load_object -> replace_pbr_sources -> prepared::admit_prepared -> register_prepared -> Context3D` certified-normal admission. This authoring unit did not rerun that route or independently measure the duration. Source below confirms the synchronous owner chain; it does not provide a new native performance result.

The initial draft at commit `2f3cf00a69e8800e78917679ebb5d872c11ccdba`, SHA-256 `92415ed67f377b68631fe355c92a624789c6533e096cc88d763626a7b5a5ebff`, selected resumable proof work in mounted Widget Update and prohibited an OS worker. PRIMARY's current attributable correction rejects that as the sole technique: it retains CPU ownership on UI and unnecessarily requires frame-spanning source-loop cursors. Those former requirements have no current force. Their history is preserved by the original commit, not by a second operative contract.

The selected correction is **one FAB-owned CPU preparation worker, HAL-owned pure normal verification on immutable CPU inputs, and a short guarded UI/Context finalize path**. It does not weaken the source law or merely move the same blocking call to another UI callback. Stored HAC certificates still require HAL's independent complete proof.

Worker CPU scope includes HAC open/read/validation/bounds and the trusted HAL CPU proof. Other material/geometry validation, Context registration, actual GPU uploads and scene/target publication retain their proper owners. Every remaining UI-thread stage must be source-attributed and bounded before claiming native responsiveness fixed. Neither a worker nor a progress spinner proves that subsequent registration/upload is short.

## 2. Source-resolved facts and missing surfaces

Coordinates refer to the inspected runtime revision and current governing working-tree documents. This candidate neither stages nor adopts their foreign edits.

| Existing source owner | Actual behavior | Consequence for the corrected split |
| --- | --- | --- |
| [Public adapter](../../src/three_d/material_api.rs), lines 843–925 | `Context3D::admit_pbr_certified_normal_chain` checks the exact public source Arc, reserves/converts metadata/exceptions/leaves, computes the canonical private digest, then synchronously calls the private verifier owner. | Calling this unchanged from UI after worker completion would repeat expensive work. Calling it on the worker would transfer Context/resource ownership. Neither is the selected protocol. |
| [Private verifier registration](../../src/three_d/mip_sampling.rs), lines 915–1003 | Validates exact role/format/sampler/scale/certificate/source association, hard/policy limits and workspace; performs `verify_normal_domain::<true,true,true,true>`; only then calls `insert_mip_chain`. | Separate the same CPU mathematical proof from live registration under HAL's guard; no worker registry insertion or admitted pending chain. |
| [CPU data and current certificate](../../src/three_d/mip_sampling.rs), lines 104–137, 254–276, 725–787 | `MipChainSource3D` has immutable levels/texels/provenance Arcs; sampler source has policy values. Current `NormalDomainCertificate3D` also contains `MipSamplerHandle3D`; current `VerifiedNormalDomain3D` retains a `MipSamplerLease3D`. | These are not already an approved worker-input/token API. Exact CPU-only views/copies, Send/Sync eligibility and isolation from handles/leases must be proved, not inferred from Arc or a pure-looking signature. |
| [Canonical digest](../../src/three_d/mip_sampling.rs), lines 789–911 | `computed_digest` includes source/body/provenance/exception data and, at lines 805–819, the actual sampler slot/generation. `same_normal_source` uses exact referents. | The HAL prepare/verify/finalize protocol must preserve this binding without sending resource handles/leases to the worker. Exact input generation and canonicalization/guard association are OPEN; hashing policy alone is insufficient. |
| [Ordered mathematical proof](../../src/three_d/mip_sampling.rs), lines 1005–1091 and 1392–1874 | Original work counter, exact recursive moments, rational grids, branch/u/v/choice traversal, ordered exception coverage and eight-corner f64 outward inequalities produce the summary/first source refusal. | Reuse the same algorithm off UI, with cooperative cancellation checkpoints; no UI-frame cursor, second proof or cheaper approximation. |
| [Final insertion](../../src/three_d/mip_sampling.rs), lines 334–424; [registry](../../src/three_d/context.rs), lines 4583–4592 | Existing successor/live resource association, retained-byte accounting and `negative_normal` texel scan precede controlled registration. Registry and accounting use existing locks. | Finish must validate live Context policy/resources and remain short. Full scans/conversion/lock-held CPU work cannot be assumed bounded away by the worker split. |
| [Differential oracle](../../src/three_d/mip_sampling.rs), lines 1876–1895; [context fixtures](../../src/tests/three_d_context.rs), lines 479–520 | Test-only wrapper preserves original traversal/reuse variants; existing fixtures compare summary integers and f64 bits. | Oracle for the future split, not a public worker API and not an executed test here. |
| [Private native wake](../../src/core/app.rs), lines 5294–5308 and 16420–16427 | App creates an EventLoopProxy for internal image dependency/admission wake. | Private `image_wake` is not public FAB task-completion authority. No verified public completion bridge is established by this source. |
| [Wake ingress and UI phase](../../src/core/app.rs), lines 19654–19666 and 17720–17733 | `UserEvent(())` marks `pending_render`; visible `AboutToWait` requests redraw. Existing post-route flush executes on UI. | Reuse canonical App/runtime ownership for a separately admitted wake-only bridge and lawful UI result consumption; no direct winit or worker mutation of application state. |
| [Update consumption](../../src/core/widget/mod.rs), lines 3076–3098; [HAL354](SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md), section 4.1 | Mounted Update can consume bounded synchronized state independently of paint demand. | It may install a READY candidate; it must not perform the long proof or become a polling-only replacement for wake. |

The normal owner remains [mip_sampling.rs](../../src/three_d/mip_sampling.rs), SHA-256 `4395c4fe32e3561c4107e3616fd3eed77e4b794a59cc4de49b6995f36563755c`. No thread-safety, completion-wake or split-verifier API is claimed implemented.

Fabiana evidence was inspected read-only. An identical retained prepared-source Arc and identities already reuse registration. New or unretained assets enter synchronous total registration. That exact existing reuse stays intact. This records neither blanket reverification nor a new external cache. The private source locator is withheld.

### 2.1 Eidos comparison: evidence and explicit limits

Read-only `the retained local evidence`, SHA-256 `bd9774e20654c1a7a5269e65ddfd52a128703c98a21091217d5fa4227a18e12a`, demonstrates a real bounded `sync_channel(1)` and named OS worker at lines 148–181, substantive computation outside the shared status lock at lines 203–213 onward, immutable Arc snapshot construction/publication at lines 293–327, and bounded `try_send` enqueue at lines 448–495.

That example is not a complete implementation of this contract: it rejects an already pending operation rather than coalescing the latest selection, publishes a wrapping status generation at line 328, uses periodic observation, and joins the worker in `Client::drop` at lines 501–506. The inspected example establishes no HAL-native completion wake or prompt cooperative cancellation. Copying those behaviors would not meet the selected latest-generation, cancellation, wake or nonblocking UI lifetime requirements. No Eidos project/session/agent semantics, clock, polling mechanism or code is imported.

## 3. Selected owner split

| Owner | Sole responsibility | Explicit non-authority |
| --- | --- | --- |
| **FAB UI selection/ingress owner** | Current request generation and selected source intent; nonblocking request submission; invalidation/cancellation intent; old compatible source/front retention; fresh result qualification and semantic installation. | No long HAC/proof work in event/flush/Update, trusted certificate creation or raw platform wake/input access. |
| **One specialized FAB CPU preparation worker** | CPU-only HAC open/read/validation/bounds; calls the trusted HAL CPU verifier on immutable source/sampler/certificate inputs; returns immutable typed candidate/completion with captured request generation. | No Context3D, Device, Queue, GPU handles, controlled resource leases, WidgetTree, focus/input, semantic Scene or viewport/front mutation. |
| **HAL CPU proof owner** | Same authoritative complete normal-domain proof, exact arithmetic/work/refusals; bounded cancellation checkpoints; nonforgeable CPU verification result against exact immutable inputs. | No second independent validator, app-supplied success flag, digest-only proof, Context registry operation, GPU allocation/upload or semantic acceptance. |
| **HAL UI/Context owner** | Guarded prepare/finalize protocol; exact CPU-input/live binding checks, policy/resources/lifetime/successor checks, short atomic resource registration and lawful GPU work. | No repeat of the full completed proof, stale token promotion or Context transfer to worker. |
| **Canonical HAL App/runtime owner** | Narrow admitted completion wake, lifecycle/current mount association and UI-phase result intake through the existing native event/frame path. | No second event loop, private timer/polling engine, public consumer winit shortcut or false SignalBus cross-thread sender. |
| **Existing scene/target/front owners** | Full material/geometry/scene qualification, existing `Viewport3D::request_pbr_scene`, prepare/commit/Image and queue-safe retirement. | A CPU-ready result is not an admitted scene, current front, displayed image or S3/S4 acceptance. |

This is one concrete owner design, not a menu. The OS CPU worker is selected; running the whole verifier in UI-frame Update slices is explicitly rejected as its sole implementation. Existing synchronous API callers must retain their supported mathematical behavior when the shared proof is factored.

## 4. Bounded requests, latest generation and typed completion

Exactly **one CPU operation may be in flight** and exactly **one coalesced latest-pending request** may be retained. There is no unbounded task queue or one thread per selection. The exact bounded completion transport, CPU byte caps, synchronization and shutdown interfaces remain adoption blocks; queue counts alone do not bound payload bytes.

On a newer UI selection the UI owner SHALL atomically advance a **nonwrapping generation**, immediately invalidate an older READY/pending result, cooperatively signal cancellation of the active operation, and replace the single pending slot with the new immutable request. Generation exhaustion must have an explicit refusal/disposition, never wrap or reuse an old generation. Identical live requests are idempotent. Only the worker's actual active operation remains in flight until its cooperative terminal checkpoint; replacement does not start concurrent proof work.

Submission and status/result intake must be nonblocking on UI. No waiting for channel capacity, worker completion, a long-held compute/status lock or an active worker join in the native input path. Heavy computation, I/O and snapshot construction must not hold a shared UI status lock. Atomic ordering, request/result publication linearization and exact capacity/refusal behavior are unselected implementation details requiring proof.

| Logical stage, not a selected public enum | Truthful meaning |
| --- | --- |
| **Requested** | UI accepted a selected request generation; it may be the single latest-pending request. The new model is not admitted/current. |
| **Preparing** | The active CPU worker performs bounded/cancellable source preparation and HAL proof on immutable data. No new normal chain, material or scene is admitted by that work. |
| **CPU READY** | Immutable candidate and HAL-produced CPU verification result are available for UI qualification. This is not a public chain, registered GPU source or permission to install a scene. |
| **Refused** | An attributable original source/proof error or actual resource/lifecycle failure, for its captured generation. Cancellation/supersession is not a malformed-normal proof. |
| **FullyAdmitted** | Relevant Context resources and then the complete consumer source transaction have passed their existing owners. Normal-chain admission alone cannot label the entire transaction complete; no display claim follows. |
| **Canceled / superseded / retired** | This generation no longer has installation authority. Late data is discarded and only its owned CPU/provisional resources are released, never a newer generation. |

Owner dataflow is **UI selection -> bounded FAB CPU preparation -> HAL guarded prepare/verify/finalize protocol (long proof on that CPU worker; live Context operations on UI only) -> immutable CPU completion -> canonical HAL wake -> UI currentness qualification and short Context finalization -> fully admitted source transaction -> ordinary viewport request/publication**. This expresses ownership dependencies, not a selected number of handoffs or a fabricated existing API. The exact prepare point when source/canonical sampler binding becomes available must be resolved; no Context may be sent to the worker to avoid that decision.

## 5. HAL pure proof, trusted result and cooperative cancellation

### 5.1 Identical mathematics, once off UI

HAL SHALL share the exact existing authoritative normal algorithm, not delegate a second validator to FAB. Preserve original stored bytes and recursive stored-parent first moments, MAG/MIN/address/LOD/shared-UV coverage, original scale, unit-witness/domain-corner bound `delta_Q=1/510`, f64 outward intervals, ordered exceptions/leaves, original work maximum and source refusal predicates. A/B/C/genuine-absence geometry/frame rules remain their original separate owner.

For an uncanceled fixed captured input, compare the same original digest/body interpretation and operation/error order through digest, moment validation, witness/exception ordering, branch/grid/cell/choice/leaf/corner proof and final account. `NormalDomainSummary3D` fields `cells`, `leaves`, `work`, `minimum_projection` and `maximum_interval_width` must match the unchanged old full verifier, including both f64 bit patterns. Existing lazy default-corner/byte/quad/axis reuse must not change proof operands/order or produce a foreign-source cache.

`NormalWork3D` retains its original checked charges and maximum; cancellation checks are operational responsiveness checks, not replacement proof work, weaker limits or a reset per UI frame. Complete successful proof occurs once off UI. UI finalization must not call the unchanged full public normal API to re-run its adapter digest and full proof. No artificial frame-time quantum or frame-spanning normal loop cursor is selected.

### 5.2 Guarded CPU input and result

HAL owns the trusted prepare/verify/finalize protocol. The CPU worker receives only eligible immutable CPU data and identity metadata; the exact copied/shared types and Send/Sync properties must be demonstrated, including errors, cancellation and completion values. Arc alone is not a safety or ownership proof. Existing `MipSamplerLease3D`, `VerifiedNormalDomain3D` and Context-bound handles remain on the Context side; the worker's CPU view/result must not retain them.

The CPU verification result must be unforgeable by the application, bound to the exact immutable source/normal scale/sampler policy/certificate generation and authenticated to HAL's prepare/finalize association. An application Boolean, serialized summary or matching SHA alone cannot mint it. The existing digest's sampler slot/generation and current public adapter's recanonicalization require an explicit HAL-owned solution; no canonical binding field is dropped to make the proof look pure.

Live Context/Device/policy/resource/previous-chain checks and their actual leases remain on UI, verified at the applicable prepare and finalization boundaries. The HAL guard must reject a mismatched, stale, retired, foreign or otherwise invalid current binding even when the CPU mathematics passed. Exact guard storage, token consumption/reuse and ordering against source/capacity errors remain OPEN. No resource is registered by merely computing the token.

### 5.3 Bounded cancellation checkpoints

New selection signals cooperative cancellation; the active worker checks it at explicit bounded proof-work checkpoints **per actual cell and nested leaf**, and within all potentially long prelude work. Digest/source-byte scanning, metadata/exception conversion/order checks, recursive moment loops, rational grid construction/sort/dedup, witness/setup and final CPU scans must not remain uninterruptible multi-second regions. Checking only before/after the entire normal role or whole verifier is insufficient.

Checkpoint placement/work bound must be source-derived and measurable without changing arithmetic, cumulative mathematical charges or first source error for an uncanceled input. A canceled prefix returns a distinct operational cancellation, never an admitted partial proof or fabricated normal failure. No private UI timer, sampling-only coverage, skipped source region or smaller mathematical budget is allowed.

HAC I/O/parse/validation/bounds also need cooperative request cancellation and finite input/storage bounds. OS I/O interruption and shutdown latency cannot be inferred from proof-work checkpoints or claimed universally bounded by a CPU instruction count. Exact I/O/cancel/shutdown behavior must be selected and qualified; a blocked worker must not block input, cause another concurrent worker, or accumulate unlimited requests.

## 6. Canonical completion wake and UI installation

Completion SHALL use a separately admitted **HAL App/runtime-owned narrow CPU-completion wake bridge**, consumed at the existing legal UI phase. The current `UserEvent(()) -> pending_render -> visible AboutToWait redraw` demonstrates an engine-owned wake ingress, not an existing public capability for FAB. Private internal `image_wake` and agent/resource wake uses do not grant an application task API.

Immutable result publication must happen-before the UI consumer can observe the wake/result. Lost-wake, coalescing, publication-versus-consumption races, stale wake generations, disconnection, closure, target/window identity, unmount and visibility must have explicit bounded lifecycle semantics. A wake is notification only: it carries no semantic mutation, Context admission or successful display evidence.

Current native `AboutToWait` returns before issuing redraw when `primary_visible=false` at app.rs:19658–19661. The bridge must therefore specify hidden/unavailable/closing window disposition, safe retained completion, restoration/liveness and no wake-after-retirement effect. Existing source alone does not prove reliable completion delivery or same-frame consumption under throttling. Exact interface, lifetime eligibility and engine phase remain adoption blocks.

UI may consume a READY immutable result through existing lawful Update/flush, check selected generation/source/mount/actual target, and perform only short Context finalization/transaction installation. It must never perform the long mathematical proof there. Polling-only `Screen::update`, permanently asserted `needs_update` as a substitute for native wake, direct FAB winit access, fake SignalBus sender, private wake timer or new general orchestration framework are forbidden. Existing HAL021 time and ordinary input/focus/capture/phase order remain unchanged.

## 7. Short finalization, front truth and finite custody

Only a current, fully verified CPU result plus valid live HAL guard may reach the existing resource insertion seam. UI finalization preserves Context ownership, actual Device/policy limits, source/provenance/role/sampler/scale/certificate/previous generations, complete retained-byte accounting and typed refusal. It consumes the trusted same-input result without re-running exhaustive verification. Exact registration/upload bounds and failure precedence require proof, not a helper renamed “finalize.”

The current adapter's exception conversion/digest and `insert_mip_chain`'s negative-BLUE scan, allocation and registry locking are concrete remaining UI-cost seams. CPU work must be attributed to its legal owner and live operations must have a separately selected bounded completion path. No universal duration or 16.67ms guarantee is inferred. If actual registration, geometry/material admission, upload or publication still stalls UI, the native responsiveness defect is not closed.

The old **compatible complete** source/front and input remain valid during preparation. Pending UI selection/status must not relabel that old model as the preparing request. After CPU completion and short Context admission, the consumer validates the complete selected generation, source identities, mount and actual target before using existing `Viewport3D::request_pbr_scene` and publication. A normal token/handle alone cannot publish a partial material or scene.

HAL355's last-good and withdrawal rules remain exact: a semantic request failure does not blank a compatible committed front; incompatible extent/format/N/Context/Device, inactive/removal or terminal Device withdraws it. Requested, CPU READY, FullyAdmitted, target-prepared/committed, registered Image, backend output and physical native observation are different stages.

The specialized worker has explicit finite CPU source/work budgets, including HAC bytes, original/derived buffers, proof metadata, scratch, active/pending/READY results and cancellation/teardown overlap. UI Context reservations/controlled leases, provisional resource custody and GPU old/current/pending/in-flight/retiring charges remain their existing owners. A worker cannot hold a Context resource lease merely to account CPU scratch; the exact HAL UI guard/FAB CPU budget connection must be selected.

Charge all actually retained copies/referents and old compatible source/front overlap under real CPU/GPU limits; request capacity of one is not a payload-byte or VRAM bound. Never hide memory in a global cache or count one allocation twice as physical memory. Canceled/stale data must release only its own ownership; resource generations retire under existing last-user/Queue-safe rules.

UI removal/closure must immediately revoke completion installation and initiate the selected cooperative shutdown/cancel policy. No unbounded history, orphaned worker, blocking join in input/unmount, or GPU/resource destruction on the CPU worker is authorized. Exact terminal lifetime, bounded result retention and release ownership remain OPEN before adoption.

## 8. Invariant and prohibition pairs

| Proposed invariant | Matching prohibition |
| --- | --- |
| **INV-373-CPU-OWNER:** one specialized FAB CPU worker, one active operation and one latest-pending request. | **FORBID-373-UI-PROOF:** long proof in Update/flush or UI-frame slicing as sole technique; thread-per-click, unbounded queue or general orchestration engine. |
| **INV-373-SOURCE:** same HAL mathematical algorithm, source, sampler, full domain and original work/refusal law. | **FORBID-373-REPAIR:** second certifier, weaker witness/budget, source/normal/frame/filter rewrite, skipped cell or SHA-only proof. |
| **INV-373-GENERATION:** atomic nonwrapping latest-selection generation and immutable typed completion. | **FORBID-373-STALE:** old result/notification installs, rearms or retires a successor; wrapping or reused generation. |
| **INV-373-CANCEL:** cooperative bounded actual-cell/leaf and prelude checkpoints. | **FORBID-373-UNINTERRUPTIBLE:** multi-second whole-role/prelude cancellation gap or cancellation treated as proof success/refusal. |
| **INV-373-TRUST:** HAL-only CPU verification result and exact live finalize guard. | **FORBID-373-FORGE:** app Boolean/digest/summary, mismatched capture or duplicate full proof on UI. |
| **INV-373-CONTEXT:** Context/Device/Queue/leases/GPU/semantic Scene remain off the worker. | **FORBID-373-TRANSFER:** worker registration/upload, second Context, background GPU authority or partial scene publication. |
| **INV-373-WAKE:** canonical HAL wake-only bridge plus legal UI result consumption. | **FORBID-373-POLL:** polling-only Screen update, direct consumer winit, fake SignalBus sender, private timer, ENV/cfg gate or second event loop. |
| **INV-373-RESPONSIVE:** nonblocking UI request/result paths and separately bounded finalization. | **FORBID-373-WAIT:** waiting for worker/queue/compute lock or active join; claiming a worker alone fixes remaining long upload/registration. |
| **INV-373-CUSTODY:** finite CPU/GPU overlap, immediate stale-install revocation and owner-correct terminal cleanup. | **FORBID-373-LEAK:** uncharged copied data, orphan worker, unlimited READY/stale history, wrong-generation release or CPU-worker GPU destruction. |
| **INV-373-STAGE:** old compatible complete front and truthful source/admission/output stages. | **FORBID-373-DISPLAY:** partial certificate/material/scene, stale-current label or CPU completion claimed as native/S3/S4 acceptance. |

## 9. Required future causal proof — not executed

The following is the future contract's evidence requirement, not tests run or implementation granted here.

| Required distinction | Independent implementation evidence |
| --- | --- |
| Shared exact proof | Original full verifier and worker-used HAL pure path on the same source/sampler/scale/certificate; identical digest/body interpretation, summary integer fields and f64 bits, cumulative original work and first source refusal. Include corrupt digest, moment bytes, exception gaps/order/surplus and actual normal witnesses. Geometry/frame failures retain their original owner, not a normal-token bypass. |
| CPU-only eligibility / trust | Prove Send/Sync of exactly admitted CPU payload/error/cancellation/result types; no Context/Device/Queue/resource leases or GPU handles in worker-owned reachability. Unforgeable token, exact capture/generation and canonical sampler binding; foreign/stale/replayed/mismatched result cannot finalize. Original synchronous callers keep the same proof law. |
| Latest selection / cancellation | Real rapid selection A→B→C: at most one active and one pending; only latest eligible candidate may install. Prompt actual-cell/nested-leaf and prelude cancellation, generation exhaustion, ready-versus-new-selection races, disconnection and finite stale cleanup; no second worker or queue growth. |
| Native idle completion wake | Existing App event loop receives the new admitted wake without polling or unrelated input; result visible at lawful UI phase. Prove lost-wake/coalescing/consume races, actual window/mount identity, hidden/restore, closure/unmount and late notifications; no stale installation or new frame owner. Headless Update calls do not prove native wake. |
| Actual input / old front | Through a genuine routed app request for Barrel, mouse/key/scroll/focus/selection remain responsive while CPU preparation/proof is unfinished; old compatible complete PBR front stays correctly associated. Only full current successor is installed, with no original source/shading change. A progress label or test-only direct callback is insufficient. |
| Finalize and remaining stages | Stage-account real HAC/read/validate/bounds, HAL CPU proof, immutable result publication, wake, UI source association/finalization, all material/geometry admission, upload and viewport publication. Demonstrate short bounded UI work under predeclared source/hardware/build/limits; never silently re-run the 3.5s proof or claim a universal 16.67ms bound. Long final registration/upload is an unresolved native blocker. |
| Resource/lifetime | Actual finite CPU and Context/GPU overlap, capacity refusal, original proof-work exhaustion, canceled pending input, removed source, retired sampler/prior generation, Context/Device failure and shutdown/unmount. No partial admission, memory laundering, old-front mislabel or resource leak. |
| End-to-end stage truth | N1 and N4 normal/source/material/shadow/HDR/sampling remain exact; distinguish FullyAdmitted from target commit/Image/backend/native visibility. Resize/incompatibility withdraws old front under existing rules. Native JC acceptance is separate from CPU or headless PASS. |

Nearest HAL proof owners are [three_d_context.rs](../../src/tests/three_d_context.rs), existing native App input/lifecycle fixtures and [three_d_viewport.rs](../../src/tests/three_d_viewport.rs). New tests/commands, actual wake interface and native support/measurement criteria require independent selection. FAB worker/consumer integration remains a separately authorized FAB unit. No test, build, CPU admission/performance, GPU/native/GUI run or asset workload is executed for this correction.

## 10. Open technical decision register

**Every item is OPEN and blocks adoption/engineering.** The specialized CPU-worker ownership, active1/latest-pending1 capacity, latest nonwrapping generation, same HAL proof, guarded short finalize and canonical wake are selected requirements. The source conditions below must be resolved by PRIMARY, not guessed by Actual.

| Adoption block | Exact unclosed implementation-source condition |
| --- | --- |
| **BLOCK-373-CPU-INPUT** | Exact immutable copied/shared CPU source/sampler/certificate/error/result/cancellation types and Send/Sync proof; no reachable Context/Device/Queue/GPU/controlled leases/semantic Scene. Preserve original derivation/referent association and public adapter semantics; current context-bound certificate/verified lease is not a ready worker payload. |
| **BLOCK-373-PROOF-PROTOCOL** | HAL trusted prepare/verify/finalize API/private witness and exact source-generation check, including current canonical digest's sampler slot/generation, prepare point, live UI guard and token consumption/reuse/error precedence. Shared exact kernel, no digest-only trust or duplicate full proof. Public names/ABI/content packing are not selected. |
| **BLOCK-373-LATEST-CANCEL** | Exact nonblocking active1/latest-pending1/result synchronization, atomic nonwrapping generation/exhaustion, linearization, cooperative cancellation work bound per real cell/nested leaf and finite digest/prelude/moment/grid/I/O/teardown conditions. No source work-limit change, multi-second uninterruptible proof or UI join. |
| **BLOCK-373-COMPLETION-WAKE** | New narrowly admitted App/runtime-owned CPU-completion wake surface and lifetime/visibility/window/mount-safe UI consumption. Prove publication ordering, lost-wake/coalescing/race handling, idle delivery, restore and no effect after unmount/closure. Private image_wake/UserEvent existence supplies no public permission or reliability proof. |
| **BLOCK-373-SHORT-FINALIZE** | Source-based bound/implementation for UI binding checks, conversion/digest/negative-BLUE scan, registry/accounting locks, atomic insertion and remaining material/geometry/upload stages. Exact owner-correct bounded completion path if any remains long; no unchanged full API replay or false native freeze closure. |
| **BLOCK-373-FINITE-CUSTODY** | Actual CPU source/scratch/result/active+pending+stale overlap and UI guard/Context/GPU old/current/provisional/in-flight charges under existing quotas; finite completion capacity, stale cleanup, worker shutdown and release ownership. Request counts do not select byte budgets; no orphan thread, hidden cache or GPU lease on worker. |
| **BLOCK-373-UI-TRANSACTION** | Exact FAB request/source/selected-generation/mount/target validation and full admitted transaction installation at legal Update/flush before ordinary viewport request; compatibility/last-good/withdrawal, refusal/cancel stage and shutdown dispositions without worker semantic mutation or input blocking. |
| **BLOCK-373-CONFORMANCE** | Exact differential corruption/refusal fixtures, cancel/work bounds, request race tests, real native wake/routed responsiveness, CPU/UI/GPU stage measurements and declared N1/N4 evidence envelope before tests. No old one-call PASS, example worker or headless frame certifies the new behavior or actual native fix. |

### 10.1 Attributable same-unit architectural supersession

On 2026-11-05 PRIMARY Daedalus, under JC's current responsiveness mandate, issued `HAL-373-SAME-UNIT-ARCHITECTURAL-CORRECTION-AFTER-EIDOS-CPU-OWNER-AUDIT-01`. It replaces the first HAL373 proposal's UI-frame proof cursor and no-OS-worker requirements with the concrete owner split in sections 3–7. The old quantum/cursor decision inventory is superseded by this current register; it must not be borrowed to prohibit the selected CPU worker or require full proof execution in Widget Update.

This records a changed **draft architecture**, not adoption, source changes or permission to weaken accepted source/Context/phase law. The initial draft's correct source facts, full independent proof, private trusted result requirement and front/resource truth are retained. Only this same file is reconciled; original history remains intact. HAL372 and all independent consumer/asset/UI drafts are unchanged.

## 11. Authority and compatibility matrix

| Current authority / evidence | Unchanged boundary |
| --- | --- |
| [HAL002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md) / [002A](SPEC-HAL-002A-Constitution-Amendment-Guidelines.md), supreme/permanent | Source/semantic/phase/ID ownership; no second renderer/Context/event loop or constitutional amendment. Worker is CPU preparation only. |
| [HAL355](SPEC-HAL-355-Native-3D-Rendering-Substrate.md), binding | Context/resource generations and leases, actual finite budgets, target-local requested/committed/last-good, queue-safe retirement and incompatible-front withdrawal. |
| [R024](SPEC-R-024-Typed-PBR-Metallic-Roughness-Materials-and-Textures.md), Adopted/Binding | Exact original source/frame/normal certificates and section 8.2.4 source/host versus supported-backend proof boundary. No relaxed normal/frame or invented GPU theorem. |
| [R028](SPEC-R-028-Texture-Sampling-Quality-and-Rendering-Conformance.md), Adopted/Binding section 6 | Complete common-UV/scale/filter/first-moment proof and exact still-live dependency reuse; FOV alone does not rescan source. Pure CPU split changes no original acceptance predicate. |
| [R027](SPEC-R-027-HDR-Scene-Color-and-Tone-Mapping.md) / [HAL370](SPEC-HAL-370-Opt-In-3D-Visual-Profile-Admission.md), binding | Full ideal radiance, actual roles/profile/capability and target requirements still apply after CPU proof. No shader/alpha/N/ceiling or publication change. |
| [HAL042](SPEC-HAL-042-Frame-Loop-and-Engine-Ticker.md) / [HAL354](SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md), binding affected clauses | Canonical App wake/input-before-Update and bounded synchronized UI result consumption. Worker does not acquire Update/WidgetTree authority; wake is not a new phase. |
| [HAL021](SPEC-HAL-021-Animations.md), binding | One engine time/Timeline owner. CPU jobs are not Timeline animation, a new timer or an extra frame advance. |
| [HAL309](SPEC-HAL-309-Documentation-System.md), adopted | Owner-selected draft correction, adoption, implementation, tests and native observation remain separate. |
| [PM000](SPEC-PM-000-Pathology-and-Mistake-Prevention-Series.md), pathology framework; [PM021](SPEC-PM-021-Telemetry-Polling-Is-Not-Animation.md), Proposed record | Symptom/owner discipline and factual update-versus-paint warning; no proposed PM measurement or prior polling example supplies completion-wake authority. |
| [HAL372](SPEC-HAL-372-Source-Qualified-3D-Object-Reveal.md), Draft/Inactive | Source-group/reveal coverage/depth/shadow algorithm remains OPEN. This freeze correction adopts no VFX, hover/outline or consumer semantic capability. |

## 12. Truthful document status

The reconciled documentary unit supplies source facts and the selected **independent CPU ownership + identical HAL proof + short guarded Context finalize + canonical completion wake** direction. It does not deliver that runtime or fix the native freeze.

HAL373 remains **DRAFT / INACTIVE / NOT BINDING**. Public ABI/CPU eligibility, trusted token/protocol, cancellation, wake, short finalize/custody and conformance decisions remain OPEN. Adoption, implementation authorization, code/test/build results, worker/consumer integration, performance/backend and JC native acceptance are **NOT GRANTED / NOT EXECUTED** by this document. A later independently reviewed engineering contract is required before runtime changes.
